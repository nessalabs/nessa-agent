import { spawn, spawnSync } from "node:child_process"
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { homedir } from "node:os"
import { join } from "node:path"

const APP = "/Applications/Nessa.app"
const SUPPORT = join(homedir(), "Library/Application Support/so.nessa.app")
const LOG = join(homedir(), ".nessa/logs/host.log")

export const sleep = (ms) => new Promise((done) => setTimeout(done, ms))

export function run(command, args, options = {}) {
  const ran = spawnSync(command, args, {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    timeout: 60_000,
    ...options,
  })
  return { ok: ran.status === 0, out: ran.stdout ?? "", err: ran.stderr ?? "" }
}

export async function until(look, ms, every = 100) {
  const end = Date.now() + ms
  for (;;) {
    const found = await look()
    if (found) return found
    if (Date.now() >= end) return undefined
    await sleep(every)
  }
}

export function openMac(hands, directory) {
  const timeline = join(directory, "windows.jsonl")
  rmSync(timeline, { force: true })
  const watcher = spawn("/bin/sh", ["-c", `exec "$0" watch 16 > "$1"`, hands, timeline], {
    stdio: "ignore",
  })
  let pictures = 0
  const processes = () =>
    run("ps", ["-axo", "pid=,ppid=,command="])
      .out.split("\n")
      .map((line) => /^\s*(\d+)\s+(\d+)\s+(.*)$/.exec(line))
      .filter(Boolean)
      .map(([, pid, parent, command]) => ({
        pid: Number(pid),
        parent: Number(parent),
        command,
      }))
  const named = (ending) =>
    processes().filter(({ command }) => command.split(" --")[0].endsWith(ending))
  return {
    close: () => watcher.kill(),
    timeline: () => (existsSync(timeline) ? readFileSync(timeline, "utf8") : ""),
    install(archive) {
      rmSync(APP, { recursive: true, force: true })
      const unpacked = run("tar", ["-C", "/Applications", "-xzf", archive])
      if (!unpacked.ok) throw new Error(`could not unpack ${archive}: ${unpacked.err}`)
    },
    clear() {
      for (const path of [
        SUPPORT,
        join(homedir(), ".nessa"),
        join(homedir(), "Library/Application Support/Nessa"),
      ])
        rmSync(path, { recursive: true, force: true })
    },
    skipSetup() {
      const path = join(SUPPORT, "settings.json")
      const settings = existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : {}
      settings.onboarding = { ...settings.onboarding, completed: true }
      writeFileSync(path, JSON.stringify(settings), { mode: 0o600 })
    },
    log: () => (existsSync(LOG) ? readFileSync(LOG, "utf8") : ""),
    open() {
      const at = Date.now()
      run("open", [APP])
      return at
    },
    nessa: () => named("Nessa.app/Contents/MacOS/Nessa"),
    panels: () => named("Nessa Panel.app/Contents/MacOS/Nessa Panel"),
    gateways: () => processes().filter(({ command }) => command.includes("/nessa server")),
    ours: () =>
      processes().filter(({ command }) => /\/(Nessa|nessa)[^/]*( |$)/.test(command)),
    pid: (name) => Number(run("pgrep", ["-x", name]).out.split("\n")[0]) || undefined,
    words: (pid) =>
      run(hands, ["read", String(pid)])
        .out.split("\n")
        .filter((line) => line.endsWith("}"))
        .map((line) => JSON.parse(line)),
    press: (pid, role, words) => run(hands, ["press", String(pid), role, words]).ok,
    click: ({ x, y }) => run(hands, ["click", String(x), String(y)]).ok,
    sweep: (pid, points, ms) =>
      run(hands, ["sweep", String(pid), String(points), String(ms)]).ok,
    keys: (script) => run("osascript", ["-e", `tell application "System Events" to ${script}`]),
    quit: () => run("osascript", ["-e", 'tell application "Nessa" to quit']),
    kill: (pid) => process.kill(pid, "SIGKILL"),
    freshKeychain() {
      const keychain = join(directory, "walk.keychain-db")
      rmSync(keychain, { force: true })
      for (const args of [
        ["create-keychain", "-p", "walk", keychain],
        ["set-keychain-settings", keychain],
        ["unlock-keychain", "-p", "walk", keychain],
        ["list-keychains", "-d", "user", "-s", keychain],
        ["default-keychain", "-d", "user", "-s", keychain],
      ]) {
        const ran = run("security", args)
        if (!ran.ok) throw new Error(`could not ${args[0]}: ${ran.err}`)
      }
    },
    keychain: () =>
      run("security", ["dump-keychain"])
        .out.split("\n")
        .filter((line) => /nessa/i.test(line)),
    picture(name) {
      const png = join(directory, `${name}.png`)
      const jpg = join(directory, `${++pictures}-${name}.jpg`)
      if (!run("screencapture", ["-x", png]).ok) return undefined
      run("sips", ["-Z", "1100", "-s", "format", "jpeg", "-s", "formatOptions", "45", png, "--out", jpg])
      rmSync(png, { force: true })
      return jpg
    },
  }
}
