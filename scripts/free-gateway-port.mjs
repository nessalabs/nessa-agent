#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import net from "node:net"
import { readFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { fileURLToPath } from "node:url"

import { gatewayPort, selectedStage } from "./gateway-port.mjs"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const args = process.argv.slice(2)
const move = args.includes("--move")
const named = args.find((arg) => arg !== "--move")
const stageName = () => named ?? selectedStage()
const override = () => (process.env.NESSA_PORT ?? "").trim()
function wanted() {
  const port = override() === "" ? gatewayPort(stageName()) : Number(override())
  if (!Number.isInteger(port) || port <= 0 || port > 65535) {
    console.error(`NESSA_PORT is not a port: ${override()}`)
    process.exit(1)
  }
  return port
}

export const MOVE_RANGE = 20
const reserved = new Set(
  Object.values(
    JSON.parse(
      readFileSync(resolve(root, "protocol/defaults/gateway-ports.json"), "utf8"),
    ).stages,
  ),
)

function run(command, args) {
  return spawnSync(command, args, { encoding: "utf8" })
}

function listeners(port) {
  if (process.platform === "win32") {
    const out = run("netstat", ["-ano", "-p", "TCP"]).stdout ?? ""
    const pids = new Set()
    for (const line of out.split(/\r?\n/)) {
      if (!new RegExp(`:${port}(?:\\s|$)`).test(line) || !/LISTENING/i.test(line))
        continue
      const pid = Number(line.trim().split(/\s+/).at(-1))
      if (Number.isFinite(pid) && pid > 0) pids.add(pid)
    }
    return [...pids].map((pid) => ({ pid, command: winCommand(pid) }))
  }

  const out = run("lsof", ["-nP", `-iTCP:${port}`, "-sTCP:LISTEN"]).stdout ?? ""
  const byPid = new Map()
  for (const line of out.split("\n").slice(1)) {
    const cols = line.trim().split(/\s+/)
    const pid = Number(cols[1])
    if (!Number.isFinite(pid) || byPid.has(pid)) continue
    byPid.set(pid, { pid, command: unixCommand(pid) })
  }
  return [...byPid.values()]
}

function unixCommand(pid) {
  const ps = run("ps", ["-p", String(pid), "-ww", "-o", "command="])
  return (ps.stdout ?? "").trim() || `(pid ${pid})`
}

function winCommand(pid) {
  const ps = run("powershell.exe", [
    "-NoProfile",
    "-Command",
    `(Get-CimInstance Win32_Process -Filter "ProcessId=${pid}").CommandLine`,
  ])
  return (ps.stdout ?? "").trim() || `(pid ${pid})`
}

function processCwd(pid) {
  if (process.platform === "win32") return ""
  const out = run("lsof", ["-a", "-p", String(pid), "-d", "cwd", "-Fn"]).stdout ?? ""
  for (const line of out.split("\n")) {
    if (line.startsWith("n")) return line.slice(1)
  }
  return ""
}

function launchdLabel(pid) {
  if (process.platform !== "darwin") return null
  const out = run("/bin/launchctl", ["list"]).stdout ?? ""
  for (const line of out.split("\n").slice(1)) {
    const [servicePid, , label] = line.split("\t")
    if (Number(servicePid) === pid && label) return label.trim()
  }
  return null
}

function isOurDevServer({ pid, command }) {
  if (!isNessaServer(command)) return false
  return belongsToThisCheckout(pid, command)
}

function isNessaServer(command) {
  return /\bnessa\b.*\bserver\b/.test(command) || /nessa-server/.test(command)
}

function belongsToThisCheckout(pid, command) {
  const cwd = processCwd(pid)
  if (cwd)
    return cwd === root || cwd.startsWith(`${root}/`) || cwd.startsWith(`${root}\\`)
  if (process.platform !== "win32") return false
  return command.includes(`${root}\\`) || command.includes(`${root}/`)
}

function killPid(pid, signal) {
  if (process.platform === "win32") {
    run("taskkill", ["/PID", String(pid), "/T", "/F"])
    return
  }
  try {
    process.kill(pid, signal)
  } catch {}
}

async function waitUntilGone(port, pid, attempts = 20) {
  for (let i = 0; i < attempts; i += 1) {
    if (!listeners(port).some((row) => row.pid === pid)) return true
    await sleep(100)
  }
  return false
}

function label(command) {
  return command.length > 120 ? `${command.slice(0, 117)}...` : command
}

function bindable(port) {
  return new Promise((done) => {
    const server = net.createServer()
    server.once("error", () => done(false))
    server.listen({ host: "127.0.0.1", port, exclusive: true }, () =>
      server.close(() => done(true)),
    )
  })
}

function ownServiceLabel() {
  const instance = (process.env.NESSA_INSTANCE ?? "").trim()
  return `so.nessa.gateway.${stageName()}${instance === "" ? "" : `.${instance}`}`
}

async function clear(port) {
  const held = []
  for (const row of listeners(port)) {
    const service = launchdLabel(row.pid)
    if (service !== null) {
      const sameNamespace = service === ownServiceLabel()
      held.push({
        movable: !sameNamespace,
        text: [
          `→ :${port} is held by the launchd service ${service} (pid ${row.pid}).`,
          `  ${label(row.command)}`,
          "  launchd restarts it the moment it is killed, so nothing here will stop it.",
          "  It is a background service, not a leftover dev server. If you truly want it",
          "  gone (it is registered again the next time its app starts):",
          `    launchctl bootout gui/$(id -u)/${service}`,
          ...(sameNamespace
            ? [
                "  It serves this run's own namespace, so a second gateway beside it would share its",
                "  credentials and stores. Stop it as above, or run under another NESSA_INSTANCE.",
              ]
            : []),
        ].join("\n"),
      })
      continue
    }

    if (isOurDevServer(row)) {
      console.error(
        `→ stopping the dev gateway this checkout left on :${port} (pid ${row.pid})`,
      )
      killPid(row.pid, "SIGTERM")
      if (!(await waitUntilGone(port, row.pid))) {
        killPid(row.pid, "SIGKILL")
        if (!(await waitUntilGone(port, row.pid)))
          held.push({
            text: `→ could not free :${port} (pid ${row.pid})`,
            movable: false,
          })
      }
      continue
    }

    const gateway = isNessaServer(row.command)
    held.push({
      movable: !gateway,
      text: [
        `→ :${port} is already in use by pid ${row.pid}, which is not ours:`,
        `  ${label(row.command)}`,
        ...(gateway
          ? [
              "  It is a Nessa gateway, probably sharing this namespace's credentials and stores.",
            ]
          : []),
      ].join("\n"),
    })
  }
  if (held.length === 0 && !(await bindable(port)))
    held.push({
      text: `→ :${port} is in use by a process this user cannot see`,
      movable: true,
    })
  return held
}

export async function choosePort({
  wanted,
  explicit,
  move,
  reserved,
  clear,
  say,
  stage,
}) {
  const spares = []
  for (let port = wanted + 1; port <= wanted + MOVE_RANGE && port <= 65535; port += 1)
    if (!reserved.has(port)) spares.push(port)

  const held = await clear(wanted)
  if (held.length === 0) {
    if (move && !explicit) for (const port of spares) await clear(port)
    return wanted
  }
  for (const { text } of held) say(text)

  if (!move || explicit || held.some(({ movable }) => !movable)) {
    say(
      explicit
        ? "  NESSA_PORT names this port on purpose, so it is not moved. Stop that process, or pick another."
        : move && held.some(({ movable }) => !movable)
          ? "  So this run does not move to another port either."
          : "  Stop it yourself, or give this run a different port: NESSA_PORT=... just server",
    )
    return null
  }

  for (const port of spares) {
    if ((await clear(port)).length > 0) continue
    say(`→ so this run's dev gateway uses :${port} instead (stage ${stage}).`)
    return port
  }

  say(
    `→ no free port in :${wanted + 1}–${wanted + MOVE_RANGE} either. Free one, or set NESSA_PORT.`,
  )
  return null
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const port = await choosePort({
    wanted: wanted(),
    explicit: override() !== "",
    move,
    reserved,
    clear,
    say: (line) => console.error(line),
    stage: stageName(),
  })
  if (port === null) process.exit(1)
  if (move) process.stdout.write(`${port}\n`)
}
