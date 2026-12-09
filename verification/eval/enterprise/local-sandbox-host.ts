import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { repoRoot } from "../src/capabilities.ts"
import { systemProcesses, waitFor } from "../src/index.ts"

const STORE = "5a5a5a5a-5a5a-5a5a-5a5a-5a5a5a5a5a5a"
const BOOTSTRAP = "nsb1.local-sandbox-host.bootstrap"
const STOP_GRACE_MS = 5_000
const CALL_TIMEOUT_MS = 30_000

export type SandboxHostInstance = {
  readonly name: string
  readonly folder: string
  readonly workspace: string
  readonly labels: Readonly<Record<string, string>> | null
  readonly pid: number | null
  readonly alive: boolean
}

export type SandboxHostAnswer<T = unknown> = {
  readonly id?: number
  readonly ok?: T
  readonly error?: string
}

export type LocalSandboxHost = {
  readonly root: string
  readonly runner: string
  call<T = unknown>(
    op: string,
    fields: Readonly<Record<string, unknown>>,
    abort: AbortSignal,
  ): Promise<SandboxHostAnswer<T>>
  instances(): readonly SandboxHostInstance[]
  crash(name: string): number | null
  close(): Promise<readonly number[]>
}

export function sandboxHostBinaries(
  environment: Readonly<Record<string, string | undefined>> = process.env,
): { readonly host: string; readonly runner: string } {
  const debug = join(repoRoot, "target/debug")
  return {
    host: join(debug, "nessa-local-sandbox-host"),
    runner:
      environment.NESSA_SANDBOX_RUNNER ?? join(debug, "nessa-sandbox-stand-in-runner"),
  }
}

export async function startLocalSandboxHost(
  options: {
    readonly root?: string
    readonly environment?: Readonly<Record<string, string | undefined>>
  } = {},
): Promise<LocalSandboxHost> {
  const { host, runner } = sandboxHostBinaries(options.environment)
  if (!existsSync(host) || !existsSync(runner)) {
    throw new Error(
      "nessa-local-sandbox-host or a sandbox runner is not built: cargo build -p nessa-sandbox --features contract-tests --bins",
    )
  }
  const processes = systemProcesses()
  const root = options.root ?? mkdtempSync(join(tmpdir(), "nessa-sandbox-host-"))
  const waiting = new Map<number, (answer: SandboxHostAnswer) => void>()
  let nextId = 0

  const child = processes.spawn({
    command: host,
    args: ["--root", root, "--runner", runner],
    env: {
      PATH: process.env.PATH ?? "",
      NESSA_DEPLOYMENT__SANDBOX_2DBOOTSTRAP: BOOTSTRAP,
    },
    holdStdin: true,
    tag: "eval-local-sandbox-host",
    onStdoutLine(line) {
      if (!line.trim()) return
      let answer: SandboxHostAnswer
      try {
        answer = JSON.parse(line) as SandboxHostAnswer
      } catch {
        return
      }
      if (typeof answer.id === "number") {
        const settle = waiting.get(answer.id)
        if (settle) {
          waiting.delete(answer.id)
          settle(answer)
        }
      }
    },
  })

  void child.exited.then(() => {
    for (const settle of waiting.values()) settle({ error: "the host exited" })
    waiting.clear()
  })

  const instancesDir = join(root, "sandboxes", "instances")
  const instances = (): readonly SandboxHostInstance[] => {
    if (!existsSync(instancesDir)) return []
    return readdirSync(instancesDir).map((name) => {
      const folder = join(instancesDir, name)
      const file = join(folder, "instance.json")
      const pidFile = join(folder, "runner.pid")
      const pid = existsSync(pidFile)
        ? Number(readFileSync(pidFile, "utf8").split(" ")[0])
        : null
      const parsedPid = pid !== null && Number.isInteger(pid) && pid > 0 ? pid : null
      return {
        name,
        folder,
        workspace: join(folder, "fs", "workspace"),
        labels: existsSync(file)
          ? ((
              JSON.parse(readFileSync(file, "utf8")) as {
                labels?: Record<string, string>
              }
            ).labels ?? null)
          : null,
        pid: parsedPid,
        alive: parsedPid !== null && processes.alive(parsedPid),
      }
    })
  }

  const call = async <T = unknown>(
    op: string,
    fields: Readonly<Record<string, unknown>>,
    abort: AbortSignal,
  ): Promise<SandboxHostAnswer<T>> => {
    if (child.exitStatus() !== undefined) {
      return { error: "the host exited" }
    }
    const id = ++nextId
    const limit = AbortSignal.any([abort, AbortSignal.timeout(CALL_TIMEOUT_MS)])
    return new Promise<SandboxHostAnswer<T>>((resolve, reject) => {
      if (limit.aborted) {
        reject(limit.reason instanceof Error ? limit.reason : new Error("aborted"))
        return
      }
      const onAbort = () => {
        waiting.delete(id)
        reject(limit.reason instanceof Error ? limit.reason : new Error("aborted"))
      }
      limit.addEventListener("abort", onAbort, { once: true })
      waiting.set(id, (answer) => {
        limit.removeEventListener("abort", onAbort)
        resolve(answer as SandboxHostAnswer<T>)
      })
      child.writeStdin?.(`${JSON.stringify({ id, op, store: STORE, ...fields })}\n`)
    })
  }

  return {
    root,
    runner,
    call,
    instances,
    crash(name) {
      const instance = instances().find((entry) => entry.name === name)
      if (instance?.pid !== null && instance?.alive) {
        processes.signal(instance.pid, "SIGKILL")
      }
      return instance?.pid ?? null
    },
    async close() {
      const pids = instances()
        .map((entry) => entry.pid)
        .filter((pid): pid is number => pid !== null)
      child.endStdin?.()
      let timer: ReturnType<typeof setTimeout> | undefined
      const done = await Promise.race([
        child.exited.then(() => true),
        new Promise<boolean>((resolve) => {
          timer = setTimeout(() => resolve(false), STOP_GRACE_MS)
        }),
      ])
      if (timer !== undefined) clearTimeout(timer)
      if (!done && child.exitStatus() === undefined && child.pid > 0) {
        processes.signalGroup(child.pid, "SIGKILL")
        await child.exited
      }
      await waitFor(
        () => !pids.some((pid) => processes.alive(pid)),
        (quiet) => quiet,
        AbortSignal.timeout(STOP_GRACE_MS),
        "sandbox host runners to exit",
      ).catch(() => {})
      const left = pids.filter((pid) => processes.alive(pid))
      for (const pid of left) processes.signal(pid, "SIGKILL")
      if (!options.root) rmSync(root, { recursive: true, force: true })
      return left
    },
  }
}
