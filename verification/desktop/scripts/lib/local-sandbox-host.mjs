import { spawn } from "node:child_process"
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createInterface } from "node:readline"
import { repoRoot } from "./server.mjs"

export function sandboxBinaries(environment = process.env) {
  const debug = join(repoRoot, "target/debug")
  return {
    host: join(debug, "nessa-local-sandbox-host"),
    runner:
      environment.NESSA_SANDBOX_RUNNER ?? join(debug, "nessa-sandbox-stand-in-runner"),
  }
}

export const STORE = "5a5a5a5a-5a5a-5a5a-5a5a-5a5a5a5a5a5a"
export const BOOTSTRAP = "nsb1.local-sandbox-host.bootstrap"

function alive(pid) {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

function jsonLines(child) {
  const waiting = new Map()
  let next = 0
  createInterface({ input: child.stdout }).on("line", (line) => {
    const answer = JSON.parse(line)
    waiting.get(answer.id)?.(answer)
    waiting.delete(answer.id)
  })
  const ended = new Promise((resolve) => child.once("exit", resolve))
  ended.then(() => {
    for (const settle of waiting.values()) settle({ error: "the host exited" })
    waiting.clear()
  })
  return {
    ended,
    call(op, fields = {}) {
      const id = ++next
      return new Promise((resolve) => {
        waiting.set(id, resolve)
        child.stdin.write(`${JSON.stringify({ id, op, store: STORE, ...fields })}\n`)
      })
    },
  }
}

export async function startFakeCloudHost(fake, options = {}) {
  const { host } = sandboxBinaries(options.environment)
  if (!existsSync(host))
    throw new Error(
      "nessa-local-sandbox-host is not built: cargo build -p nessa-sandbox --features contract-tests --bins",
    )
  const root = mkdtempSync(join(tmpdir(), `nessa-${fake}-host-`))
  const child = spawn(host, ["--root", root, "--fake", fake], {
    env: { PATH: process.env.PATH, NESSA_DEPLOYMENT__SANDBOX_2DBOOTSTRAP: BOOTSTRAP },
    stdio: ["pipe", "pipe", "inherit"],
  })
  const { call, ended } = jsonLines(child)
  let turn = Promise.resolve()
  return {
    call,
    exclusive(work) {
      const done = turn.then(work)
      turn = done.catch(() => {})
      return done
    },
    async close() {
      child.stdin.end()
      await Promise.race([ended, new Promise((resolve) => setTimeout(resolve, 5_000))])
      if (child.exitCode === null) child.kill("SIGKILL")
      await ended
      rmSync(root, { recursive: true, force: true })
    },
  }
}

export async function startLocalSandboxHost(options = {}) {
  const { host, runner } = sandboxBinaries(options.environment)
  if (!existsSync(host) || !existsSync(runner))
    throw new Error(
      "nessa-local-sandbox-host or a sandbox runner is not built: cargo build -p nessa-sandbox --features contract-tests --bins",
    )
  const root = options.root ?? mkdtempSync(join(tmpdir(), "nessa-sandbox-host-"))
  const child = spawn(host, ["--root", root, "--runner", runner], {
    env: { PATH: process.env.PATH, NESSA_DEPLOYMENT__SANDBOX_2DBOOTSTRAP: BOOTSTRAP },
    stdio: ["pipe", "pipe", "inherit"],
  })
  const { call, ended } = jsonLines(child)
  const instances = join(root, "sandboxes", "instances")
  const table = () => {
    if (!existsSync(instances)) return []
    return readdirSync(instances).map((name) => {
      const folder = join(instances, name)
      const file = join(folder, "instance.json")
      const pidFile = join(folder, "runner.pid")
      const pid = existsSync(pidFile)
        ? Number(readFileSync(pidFile, "utf8").split(" ")[0])
        : null
      return {
        name,
        folder,
        workspace: join(folder, "fs", "workspace"),
        labels: existsSync(file) ? JSON.parse(readFileSync(file, "utf8")).labels : null,
        pid,
        alive: pid !== null && alive(pid),
      }
    })
  }

  return {
    root,
    runner,
    call,
    instances: table,
    crash(name) {
      const instance = table().find((entry) => entry.name === name)
      if (instance?.alive) process.kill(instance.pid, "SIGKILL")
      return instance?.pid ?? null
    },
    async close() {
      const pids = table()
        .map((entry) => entry.pid)
        .filter(Boolean)
      child.stdin.end()
      await Promise.race([ended, new Promise((resolve) => setTimeout(resolve, 5_000))])
      if (child.exitCode === null) child.kill("SIGKILL")
      await ended
      const end = Date.now() + 5_000
      while (pids.some(alive) && Date.now() < end)
        await new Promise((resolve) => setTimeout(resolve, 100))
      if (!options.root) rmSync(root, { recursive: true, force: true })
      return pids.filter(alive)
    },
  }
}
