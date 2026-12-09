#!/usr/bin/env node
import { existsSync, mkdirSync, readFileSync, rmSync } from "node:fs"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { systemProcesses } from "../../src/process.ts"

const [scope, verb, ...rest] = process.argv.slice(2)
if (scope !== "--user") process.exit(2)
const home = process.env.HOME ?? ""
const state = join(home, ".fake-systemd")
mkdirSync(state, { recursive: true })
const unitName = rest.filter((word) => !word.startsWith("--")).at(-1) ?? ""
const pidFile = (name: string) => join(state, `${name}.pid`)
const processes = systemProcesses()

function alive(pid: number): boolean {
  try {
    const stat = readFileSync(`/proc/${pid}/stat`, "utf8")
    return !/^\d+ \(.*\) Z/.test(stat)
  } catch {
    return false
  }
}

function running(name: string): number | null {
  if (!existsSync(pidFile(name))) return null
  const pid = Number(readFileSync(pidFile(name), "utf8").trim())
  return Number.isInteger(pid) && pid > 0 && alive(pid) ? pid : null
}

function expand(text: string): string {
  return text.replaceAll("%h", home).replaceAll("%t", process.env.XDG_RUNTIME_DIR ?? "")
}

function start(name: string): void {
  if (running(name) !== null) return
  const lines = readFileSync(join(home, ".config/systemd/user", name), "utf8").split("\n")
  const value = (key: string) =>
    lines
      .filter((line) => line.startsWith(`${key}=`))
      .map((line) => line.slice(key.length + 1))
  const condition = value("ConditionPathIsDirectory")[0]
  if (condition && !existsSync(expand(condition))) return
  const environment: Record<string, string> = {
    PATH: process.env.PATH ?? "",
    HOME: home,
  }
  for (const line of value("Environment")) {
    for (const pair of line.split(" ")) {
      const at = pair.indexOf("=")
      if (at > 0) environment[pair.slice(0, at)] = expand(pair.slice(at + 1))
    }
  }
  const [command, ...args] = expand(value("ExecStart")[0] ?? "").split(" ")
  const logPath = join(state, `${name}.log`)
  const result = processes.run(
    "sh",
    [
      "-c",
      'log="$1"; pidfile="$2"; shift 2; "$@" >>"$log" 2>&1 </dev/null & echo "$!" > "$pidfile"',
      "sh",
      logPath,
      pidFile(name),
      command,
      ...args,
    ],
    environment,
    `fake-systemctl-${process.pid}`,
  )
  if (result.status !== 0) {
    process.stderr.write(`fake systemctl start failed: ${result.stderr}\n`)
    process.exit(1)
  }
}

async function stop(name: string): Promise<void> {
  const pid = running(name)
  if (pid !== null) {
    processes.signal(pid, "SIGTERM")
    for (let i = 0; i < 300 && alive(pid); i += 1) await sleep(100)
    if (alive(pid)) processes.signal(pid, "SIGKILL")
    for (let i = 0; i < 50 && alive(pid); i += 1) await sleep(100)
  }
  rmSync(pidFile(name), { force: true })
}

async function main(): Promise<void> {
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
      process.stderr.write(`fake systemctl: ${verb ?? ""} is not supported\n`)
      process.exit(1)
  }
}

void main()
