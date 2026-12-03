#!/usr/bin/env node
import { spawn } from "node:child_process"
import {
  existsSync,
  mkdirSync,
  openSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"

const [scope, verb, ...rest] = process.argv.slice(2)
if (scope !== "--user") process.exit(2)
const home = process.env.HOME
const state = join(home, ".fake-systemd")
mkdirSync(state, { recursive: true })
const unitName = rest.filter((word) => !word.startsWith("--")).at(-1)
const pidFile = (name) => join(state, `${name}.pid`)

function alive(pid) {
  try {
    const stat = readFileSync(`/proc/${pid}/stat`, "utf8")
    return !/^\d+ \(.*\) Z/.test(stat)
  } catch {
    return false
  }
}

function running(name) {
  if (!existsSync(pidFile(name))) return null
  const pid = Number(readFileSync(pidFile(name), "utf8"))
  return alive(pid) ? pid : null
}

function expand(text) {
  return text.replaceAll("%h", home).replaceAll("%t", process.env.XDG_RUNTIME_DIR)
}

function start(name) {
  if (running(name)) return
  const lines = readFileSync(join(home, ".config/systemd/user", name), "utf8").split("\n")
  const value = (key) =>
    lines
      .filter((line) => line.startsWith(`${key}=`))
      .map((line) => line.slice(key.length + 1))
  const condition = value("ConditionPathIsDirectory")[0]
  if (condition && !existsSync(expand(condition))) return
  const environment = { PATH: process.env.PATH, HOME: home }
  for (const line of value("Environment"))
    for (const pair of line.split(" ")) {
      const at = pair.indexOf("=")
      environment[pair.slice(0, at)] = expand(pair.slice(at + 1))
    }
  const [command, ...args] = expand(value("ExecStart")[0]).split(" ")
  const log = openSync(join(state, `${name}.log`), "a")
  const child = spawn(command, args, {
    env: environment,
    detached: true,
    stdio: ["ignore", log, log],
  })
  writeFileSync(pidFile(name), String(child.pid))
  child.unref()
}

async function stop(name) {
  const pid = running(name)
  if (pid) {
    process.kill(pid, "SIGTERM")
    for (let i = 0; i < 300 && alive(pid); i += 1) await sleep(100)
    if (alive(pid)) process.kill(pid, "SIGKILL")
    for (let i = 0; i < 50 && alive(pid); i += 1) await sleep(100)
  }
  rmSync(pidFile(name), { force: true })
}

switch (verb) {
  case "show-environment":
  case "daemon-reload":
  case "enable":
    break
  case "start":
    start(unitName)
    break
  case "stop":
  case "disable":
    await stop(unitName)
    break
  case "is-active": {
    const active = running(unitName) !== null
    process.stdout.write(active ? "active\n" : "inactive\n")
    process.exit(active ? 0 : 3)
    break
  }
  default:
    process.stderr.write(`fake systemctl: ${verb} is not supported\n`)
    process.exit(1)
}
