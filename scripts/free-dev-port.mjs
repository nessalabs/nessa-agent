#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { dirname, resolve } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { fileURLToPath } from "node:url"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const ports = [1420, 1421]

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

function isNessaVite({ pid, command }) {
  if (!belongsToThisCheckout(pid, command)) return false
  return /\bvite\b/.test(command) || /node_modules[/\\]\.bin[/\\]vite/.test(command)
}

const NESTED_CHECKOUTS = `${root}/.claude/worktrees/`

function belongsToThisCheckout(pid, command) {
  const cwd = processCwd(pid)
  if (cwd && cwd.startsWith(NESTED_CHECKOUTS)) return false
  if (cwd)
    return cwd === root || cwd.startsWith(`${root}/`) || cwd.startsWith(`${root}\\`)
  if (process.platform !== "win32") return false
  return command.includes(`${root}\\`) || command.includes(`${root}/`)
}

function killPid(pid) {
  if (process.platform === "win32") {
    run("taskkill", ["/PID", String(pid), "/T", "/F"])
    return
  }
  try {
    process.kill(pid, "SIGTERM")
  } catch {
    return
  }
}

async function waitUntilFree(port, pid, attempts = 20) {
  for (let i = 0; i < attempts; i += 1) {
    const still = listeners(port).some((row) => row.pid === pid)
    if (!still) return true
    await sleep(100)
  }
  return false
}

let failed = false

for (const port of ports) {
  const rows = listeners(port)
  if (rows.length === 0) continue

  for (const row of rows) {
    if (isNessaVite(row)) {
      console.error(`→ freeing :${port} (nessa vite pid ${row.pid})`)
      killPid(row.pid)
      if (!(await waitUntilFree(port, row.pid))) {
        console.error(
          `→ pid ${row.pid} still listening on :${port} after SIGTERM; sending SIGKILL`,
        )
        try {
          if (process.platform === "win32") killPid(row.pid)
          else process.kill(row.pid, "SIGKILL")
        } catch {}
        if (!(await waitUntilFree(port, row.pid))) {
          console.error(`→ could not free :${port} (pid ${row.pid})`)
          failed = true
        }
      }
      continue
    }

    const label =
      row.command.length > 120 ? `${row.command.slice(0, 117)}...` : row.command
    console.error(`→ port ${port} is already in use by pid ${row.pid}, not a Nessa vite:`)
    console.error(`  ${label}`)
    console.error(
      `  stop that process (or the Cursor Agents preview forwarding this port), then retry`,
    )
    failed = true
  }
}

if (failed) process.exit(1)
