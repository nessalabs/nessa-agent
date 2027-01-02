import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { homedir } from "node:os"
import { join } from "node:path"
import { systemProcesses } from "../src/process.ts"
import { readTimeline } from "./timeline.mjs"

export const INSTALLED = "/Applications/Nessa.app"
export const KEYCHAIN_PASSWORD = "walk"
const SUPPORT = join(homedir(), "Library/Application Support/so.nessa.app")
const LOG = join(homedir(), ".nessa/logs/host.log")

export const sleep = (ms) => new Promise((done) => setTimeout(done, ms))

const TAG = "nessa-mac-walk"
const processes = systemProcesses()

export function run(command, args) {
  const { status, stdout, stderr } = processes.run(command, args, process.env, TAG)
  return { ok: status === 0, out: stdout, err: stderr }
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

export function isThrowaway(platform, env) {
  return platform === "darwin" && env.RUNNER_ENVIRONMENT === "github-hosted"
}

export function openMac(hands, directory) {
  if (!isThrowaway(process.platform, process.env))
    throw new Error(
      "this walk replaces the installed Nessa, its data and the default keychain, so it runs only on a Mac that GitHub throws away afterwards",
    )
  const timeline = join(directory, "windows.jsonl")
  rmSync(timeline, { force: true })
  const watcher = processes.spawn({
    command: "/bin/sh",
    args: ["-c", `exec "$0" watch 16 > "$1"`, hands, timeline],
    env: process.env,
    tag: TAG,
  })
  let pictures = 0
  const everyProcess = () => {
    const ran = run("ps", ["-axo", "pid=,ppid=,command="])
    if (!ran.ok) throw new Error(`could not list what runs: ${ran.err}`)
    return ran.out
  }
  const listed = () =>
    everyProcess()
      .split("\n")
      .map((line) => /^\s*(\d+)\s+(\d+)\s+(.*)$/.exec(line))
      .filter(Boolean)
      .map(([, pid, parent, command]) => ({
        pid: Number(pid),
        parent: Number(parent),
        command,
      }))
  const named = (ending) =>
    listed().filter(({ command }) => command.split(" --")[0].endsWith(ending))
  return {
    close: () => processes.signal(watcher.pid, "SIGTERM"),
    timeline() {
      if (watcher.exitStatus() !== undefined)
        throw new Error("the windows are no longer watched")
      return existsSync(timeline) ? readFileSync(timeline, "utf8") : ""
    },
    install(app) {
      rmSync(INSTALLED, { recursive: true, force: true })
      const copied = run("ditto", [app, INSTALLED])
      if (!copied.ok) throw new Error(`could not install ${app}: ${copied.err}`)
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
      run("open", [INSTALLED])
      return at
    },
    nessa: () => named("Nessa.app/Contents/MacOS/Nessa"),
    panels: () => named("Nessa Panel.app/Contents/MacOS/Nessa Panel"),
    gateways: () => listed().filter(({ command }) => command.includes("/nessa server")),
    pid: (name) => Number(run("pgrep", ["-x", name]).out.split("\n")[0]) || undefined,
    words(pid) {
      const ran = run(hands, ["read", String(pid)])
      return ran.ok ? readTimeline(ran.out) : []
    },
    front: () => Number(run(hands, ["front"]).out) || undefined,
    press: (pid, role, words) => run(hands, ["press", String(pid), role, words]).ok,
    click: ({ x, y }) => run(hands, ["click", String(x), String(y)]).ok,
    sweep: (pid, points, ms) =>
      run(hands, ["sweep", String(pid), String(points), String(ms)]).ok,
    keys: (script) =>
      run("osascript", ["-e", `tell application "System Events" to ${script}`]),
    warmSystemSettings: () => run("open", ["-g", "-a", "System Settings"]),
    closeSystemSettings: () =>
      run("osascript", ["-e", 'tell application "System Settings" to quit']),
    quit: () => run("osascript", ["-e", 'tell application "Nessa" to quit']),
    kill: (pid, how = "SIGKILL") => processes.signal(pid, how),
    freshKeychain() {
      const keychain = join(directory, "walk.keychain-db")
      rmSync(keychain, { force: true })
      for (const args of [
        ["create-keychain", "-p", KEYCHAIN_PASSWORD, keychain],
        ["set-keychain-settings", keychain],
        ["unlock-keychain", "-p", KEYCHAIN_PASSWORD, keychain],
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
      const made = run("sips", [
        "-Z",
        "1100",
        "-s",
        "format",
        "jpeg",
        "-s",
        "formatOptions",
        "45",
        png,
        "--out",
        jpg,
      ])
      rmSync(png, { force: true })
      return made.ok ? jpg : undefined
    },
  }
}
