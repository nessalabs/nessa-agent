import { spawn } from "node:child_process"
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createInterface } from "node:readline"
import { repoRoot } from "./server.mjs"

/**
 * The local-process sandbox provider for stress steps (P2-6b): the host
 * binary `nessa-local-sandbox-host` drives `LocalProcessProvider`, one JSON
 * line per call, and the provider's process table is read straight from its
 * folders (`instance.json` and `runner.pid` per instance). The runner is
 * P2-6a's binary once built, else the stand-in runner with the same command
 * line. `cargo build -p nessa-sandbox --features contract-tests --bins`
 * builds both of ours.
 */
export function sandboxBinaries(environment = process.env) {
  const debug = join(repoRoot, "target/debug")
  const runner = [
    environment.NESSA_SANDBOX_RUNNER,
    join(debug, "nessa-sandbox-runner"),
    join(debug, "nessa-sandbox-stand-in-runner"),
  ].find((path) => path && existsSync(path))
  return { host: join(debug, "nessa-local-sandbox-host"), runner }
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

/** Starts a host on a fresh folder. `close()` ends it and every runner. */
export async function startLocalSandboxHost(options = {}) {
  const { host, runner } = sandboxBinaries(options.environment)
  if (!existsSync(host) || !runner)
    throw new Error(
      "nessa-local-sandbox-host or a sandbox runner is not built: cargo build -p nessa-sandbox --features contract-tests --bins",
    )
  const root = options.root ?? mkdtempSync(join(tmpdir(), "nessa-sandbox-host-"))
  const child = spawn(host, ["--root", root, "--runner", runner], {
    env: { PATH: process.env.PATH, NESSA_DEPLOYMENT__SANDBOX_BOOTSTRAP: BOOTSTRAP },
    stdio: ["pipe", "pipe", "inherit"],
  })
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
  const instances = join(root, "sandboxes", "instances")

  return {
    root,
    runner,
    /** One provider call; resolves to `{ok}` or `{error}`. */
    call(op, fields = {}) {
      const id = ++next
      return new Promise((resolve) => {
        waiting.set(id, resolve)
        child.stdin.write(`${JSON.stringify({ id, op, store: STORE, ...fields })}\n`)
      })
    },
    /** The process table: each instance's labels, runner pid and whether it lives. */
    instances() {
      if (!existsSync(instances)) return []
      return readdirSync(instances).map((name) => {
        const folder = join(instances, name)
        const file = join(folder, "instance.json")
        const pidFile = join(folder, "runner.pid")
        const pid = existsSync(pidFile) ? Number(readFileSync(pidFile, "utf8")) : null
        return {
          name,
          folder,
          workspace: join(folder, "fs", "workspace"),
          labels: existsSync(file) ? JSON.parse(readFileSync(file, "utf8")).labels : null,
          pid,
          alive: pid !== null && alive(pid),
        }
      })
    },
    /** Kills an instance's runner as a crash would. */
    crash(name) {
      const instance = this.instances().find((entry) => entry.name === name)
      if (instance?.alive) process.kill(instance.pid, "SIGKILL")
      return instance?.pid ?? null
    },
    async close() {
      const pids = this.instances().map((entry) => entry.pid).filter(Boolean)
      child.stdin.end()
      await Promise.race([ended, new Promise((resolve) => setTimeout(resolve, 5_000))])
      if (child.exitCode === null) child.kill("SIGKILL")
      await ended
      if (!options.root) rmSync(root, { recursive: true, force: true })
      return pids.filter(alive)
    },
  }
}
