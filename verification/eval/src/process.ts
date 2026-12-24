import { spawn, spawnSync } from "node:child_process"
import { appendFileSync, readdirSync, readFileSync, readlinkSync } from "node:fs"
import type { ChildProcessHandle, ExitStatus, RunResult } from "./api.ts"

export const WORLD_TAG = "NESSA_EVAL_WORLD"
export const EVAL_LOG_VARIABLE = "NESSA_EVAL_LOG"

export type SpawnRequest = {
  readonly command: string
  readonly args: readonly string[]
  readonly env: Readonly<Record<string, string>>
  readonly cwd?: string
  readonly tag: string
  readonly holdStdin?: boolean
  readonly stdin?: string | Uint8Array
  readonly onStdoutLine?: (line: string) => void
  readonly onStdout?: (chunk: Buffer) => void
  readonly onStderr?: (chunk: Buffer) => void
}

export type TaggedProcess = {
  readonly pid: number
  readonly command: string
}

export type Search = {
  readonly tag: string
  readonly root?: string
}

export type JsonRpcSession = {
  call(
    method: string,
    params: unknown,
    abort?: AbortSignal,
  ): Promise<Record<string, unknown>>
  close(): void
}

export type ProcessPort = {
  spawn(request: SpawnRequest): ChildProcessHandle
  signalGroup(groupId: number, signal: NodeJS.Signals): boolean
  signal(pid: number, signal: NodeJS.Signals): boolean
  alive(pid: number): boolean
  groupMembers(groupId: number): readonly number[]
  left(search: Search): readonly TaggedProcess[]
  run(
    command: string,
    args: readonly string[],
    env: Readonly<Record<string, string>>,
    tag: string,
  ): RunResult
  runUntil(request: SpawnRequest, abort: AbortSignal): Promise<RunResult>
  openJsonRpc(request: SpawnRequest): JsonRpcSession
}

const OUTPUT_LIMIT = 64 * 1024

function send(target: number, signal: NodeJS.Signals): boolean {
  try {
    process.kill(target, signal)
    return true
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ESRCH") return false
    throw error
  }
}

function isAlive(pid: number): boolean {
  if (!Number.isInteger(pid) || pid <= 0) return false
  try {
    process.kill(pid, 0)
    return true
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code
    if (code === "ESRCH") return false
    if (code === "EPERM") return true
    throw error
  }
}

function readOr(read: () => string): string {
  try {
    return read()
  } catch {
    return ""
  }
}

function under(root: string | undefined, text: string): boolean {
  if (root === undefined || text === "") return false
  return text === root || text.includes(`${root}/`) || text.includes(`${root}\\`)
}

export type TrackedProcess = {
  readonly pid: number
  readonly tag: string
  readonly command: string
  readonly cwd?: string
}

export function trackedLeft(
  tracked: Map<number, TrackedProcess>,
  search: Search,
  alive: (pid: number) => boolean = isAlive,
): readonly TaggedProcess[] {
  const found: TaggedProcess[] = []
  for (const [pid, entry] of tracked) {
    if (!alive(pid)) {
      tracked.delete(pid)
      continue
    }
    const matched =
      entry.tag === search.tag ||
      under(search.root, entry.command) ||
      under(search.root, entry.cwd ?? "")
    if (matched) found.push({ pid, command: entry.command })
  }
  return found
}

export function trackProcess(
  tracked: Map<number, TrackedProcess>,
  child: { readonly pid?: number },
  request: Pick<SpawnRequest, "tag" | "command" | "args" | "cwd">,
): () => void {
  const pid = child.pid
  if (pid === undefined) return () => {}
  const entry: TrackedProcess = {
    pid,
    tag: request.tag,
    command: [request.command, ...request.args].join(" "),
    cwd: request.cwd,
  }
  tracked.set(pid, entry)
  return () => {
    if (tracked.get(pid) === entry) tracked.delete(pid)
  }
}

export function trackedGroupMembers(
  tracked: ReadonlyMap<number, TrackedProcess>,
  groupId: number,
  alive: (pid: number) => boolean = isAlive,
): readonly number[] {
  if (!Number.isInteger(groupId) || groupId <= 0) return []
  return tracked.has(groupId) && alive(groupId) ? [groupId] : []
}

function win32Kill(groupId: number, signal: NodeJS.Signals): boolean {
  if (!isAlive(groupId)) return false
  const killed = spawnSync("taskkill", ["/PID", String(groupId), "/T", "/F"], {
    stdio: "ignore",
    windowsHide: true,
  })
  if (killed.status === 0) return true
  return isAlive(groupId) ? send(groupId, signal) : false
}

export function killTrackedGroup(
  tracked: ReadonlyMap<number, TrackedProcess>,
  groupId: number,
  signal: NodeJS.Signals,
  kill: (pid: number, signal: NodeJS.Signals) => boolean = win32Kill,
): boolean {
  if (!Number.isInteger(groupId) || groupId <= 0) return false
  if (signal === "SIGSTOP" || signal === "SIGCONT") return false
  if (!tracked.has(groupId)) return false
  return kill(groupId, signal)
}

function linuxLeft(entry: string, root: string | undefined): readonly TaggedProcess[] {
  const found: TaggedProcess[] = []
  for (const name of readdirSync("/proc")) {
    if (!/^\d+$/.test(name)) continue
    const pid = Number(name)
    if (pid === process.pid) continue
    const command = readOr(() => readFileSync(`/proc/${name}/cmdline`, "utf8"))
      .split("\0")
      .join(" ")
      .trim()
    const tagged = readOr(() => readFileSync(`/proc/${name}/environ`, "utf8"))
      .split("\0")
      .includes(entry)
    const rooted =
      under(root, command) ||
      under(
        root,
        readOr(() => readlinkSync(`/proc/${name}/cwd`)),
      )
    if (!tagged && !rooted) continue
    const stat = readOr(() => readFileSync(`/proc/${name}/stat`, "utf8"))
    const state = stat.slice(stat.lastIndexOf(")") + 2, stat.lastIndexOf(")") + 3)
    if (stat === "" || state === "Z" || state === "X") continue
    found.push({ pid, command })
  }
  return found
}

export function statGroup(stat: string): { state: string; group: number } | undefined {
  const fields = stat.slice(stat.lastIndexOf(")") + 2).split(" ")
  const group = Number(fields[2])
  if (fields.length < 3 || !Number.isInteger(group)) return undefined
  return { state: fields[0], group }
}

function linuxGroupMembers(groupId: number): readonly number[] {
  const members: number[] = []
  for (const name of readdirSync("/proc")) {
    if (!/^\d+$/.test(name)) continue
    const read = statGroup(readOr(() => readFileSync(`/proc/${name}/stat`, "utf8")))
    if (read === undefined || read.group !== groupId) continue
    if (read.state === "Z" || read.state === "X") continue
    members.push(Number(name))
  }
  return members
}

export function psGroupMembers(listing: string, groupId: number): readonly number[] {
  const members: number[] = []
  for (const line of listing.split("\n")) {
    const match = /^\s*(\d+)\s+(\d+)\s+(\S+)/.exec(line)
    if (!match || Number(match[2]) !== groupId || match[3].startsWith("Z")) continue
    members.push(Number(match[1]))
  }
  return members
}

function macGroupMembers(groupId: number): readonly number[] {
  const listed = spawnSync("ps", ["-axo", "pid=,pgid=,stat="], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  })
  if (listed.error) throw listed.error
  if (listed.status !== 0)
    throw new Error(`ps exited with ${listed.status}: ${listed.stderr}`)
  return psGroupMembers(listed.stdout, groupId)
}

export function workingFolders(listing: string): ReadonlyMap<number, string> {
  const folders = new Map<number, string>()
  let pid: number | undefined
  for (const line of listing.split("\n")) {
    if (line.startsWith("p")) pid = Number(line.slice(1))
    else if (line.startsWith("n") && pid !== undefined) folders.set(pid, line.slice(1))
  }
  return folders
}

function macWorkingFolders(root: string | undefined): ReadonlyMap<number, string> {
  if (root === undefined) return new Map()
  const listed = spawnSync("lsof", ["-nP", "-w", "-d", "cwd", "-Fpn"], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  })
  if (listed.error) throw listed.error
  return workingFolders(listed.stdout)
}

function macLeft(entry: string, root: string | undefined): readonly TaggedProcess[] {
  const listed = spawnSync("ps", ["-axeww", "-o", "pid=,stat=,command="], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  })
  if (listed.error) throw listed.error
  if (listed.status !== 0)
    throw new Error(`ps exited with ${listed.status}: ${listed.stderr}`)
  const folders = macWorkingFolders(root)
  const found: TaggedProcess[] = []
  for (const line of listed.stdout.split("\n")) {
    const match = /^\s*(\d+)\s+(\S+)\s+(.*)$/.exec(line)
    if (!match) continue
    const pid = Number(match[1])
    if (pid === process.pid || match[2].startsWith("Z")) continue
    if (
      !match[3].split(/\s+/).includes(entry) &&
      !under(root, match[3]) &&
      !under(root, folders.get(pid) ?? "")
    )
      continue
    found.push({ pid, command: match[3] })
  }
  return found
}

export function systemProcesses(): ProcessPort {
  const tracked = new Map<number, TrackedProcess>()
  const track = (child: { readonly pid?: number }, request: SpawnRequest) =>
    trackProcess(tracked, child, request)
  const killGroup = (groupId: number, signal: NodeJS.Signals): boolean => {
    if (process.platform !== "win32") return send(-groupId, signal)
    return killTrackedGroup(tracked, groupId, signal)
  }
  return {
    spawn(request) {
      const env: Record<string, string> = { ...request.env, [WORLD_TAG]: request.tag }
      const logFile = env[EVAL_LOG_VARIABLE]
      delete env[EVAL_LOG_VARIABLE]
      const child = spawn(request.command, [...request.args], {
        cwd: request.cwd,
        env,
        detached: true,
        stdio: [
          request.holdStdin || request.stdin !== undefined ? "pipe" : "ignore",
          "pipe",
          "pipe",
        ],
      })
      const untrack = track(child, request)
      if (request.holdStdin || request.stdin !== undefined) {
        child.stdin?.on("error", () => {})
      }
      if (request.stdin !== undefined) {
        child.stdin?.end(request.stdin)
      }
      child.once("exit", () => {
        untrack()
        child.stdin?.destroy()
      })
      let text = ""
      let stdoutBuffer = ""
      const keep = (chunk: Buffer) => {
        text = (text + chunk.toString("utf8")).slice(-OUTPUT_LIMIT)
        if (logFile !== undefined) {
          try {
            appendFileSync(logFile, chunk)
          } catch (error) {
            if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error
          }
        }
      }
      const flushStdoutLine = () => {
        if (request.onStdoutLine !== undefined && stdoutBuffer.length > 0) {
          const trailing = stdoutBuffer.replace(/\r$/, "")
          stdoutBuffer = ""
          request.onStdoutLine(trailing)
        }
      }
      const drainStdout =
        request.onStdout !== undefined || request.onStdoutLine !== undefined
      const drainStderr = request.onStderr !== undefined
      child.stdout?.on("data", (chunk: Buffer) => {
        keep(chunk)
        request.onStdout?.(chunk)
        if (request.onStdoutLine !== undefined) {
          stdoutBuffer += chunk.toString("utf8")
          for (;;) {
            const newline = stdoutBuffer.indexOf("\n")
            if (newline === -1) break
            const line = stdoutBuffer.slice(0, newline).replace(/\r$/, "")
            stdoutBuffer = stdoutBuffer.slice(newline + 1)
            request.onStdoutLine(line)
          }
        }
      })
      child.stdout?.once("end", flushStdoutLine)
      child.stdout?.once("close", flushStdoutLine)
      child.stderr?.on("data", (chunk: Buffer) => {
        keep(chunk)
        request.onStderr?.(chunk)
      })
      let status: ExitStatus | undefined
      const exited = new Promise<ExitStatus>((resolve) => {
        child.once("exit", (code, signal) => {
          status = { code, signal }
          if (!drainStdout) {
            child.stdout?.destroy()
          }
          if (!drainStderr) {
            child.stderr?.destroy()
          }
          const pending: Promise<void>[] = []
          for (const [shouldDrain, stream] of [
            [drainStdout, child.stdout],
            [drainStderr, child.stderr],
          ] as const) {
            if (shouldDrain && stream && !stream.readableEnded) {
              pending.push(
                new Promise<void>((done) => {
                  stream.once("end", done)
                  stream.once("close", done)
                }),
              )
            }
          }
          if (pending.length > 0) {
            void Promise.all(pending).then(() => {
              flushStdoutLine()
              resolve(status!)
            })
          } else {
            flushStdoutLine()
            resolve(status)
          }
        })
        child.once("error", (error) => {
          untrack()
          text += `\n${error.message}\n`
          status = { code: null, signal: null }
          resolve(status)
        })
      })
      return {
        pid: child.pid ?? -1,
        exited,
        exitStatus: () => status,
        output: () => text,
        writeStdin: (chunk) => {
          if (status === undefined && child.stdin && !child.stdin.destroyed) {
            child.stdin.write(chunk)
          }
        },
        endStdin: () => {
          if (status === undefined && child.stdin && !child.stdin.destroyed) {
            child.stdin.end()
          }
        },
      }
    },
    signalGroup(groupId, signal) {
      if (!Number.isInteger(groupId) || groupId <= 0) return false
      return killGroup(groupId, signal)
    },
    signal(pid, signal) {
      if (!Number.isInteger(pid) || pid <= 0) return false
      return send(pid, signal)
    },
    alive(pid) {
      return isAlive(pid)
    },
    groupMembers(groupId) {
      if (!Number.isInteger(groupId) || groupId <= 0) return []
      if (process.platform === "win32") return trackedGroupMembers(tracked, groupId)
      return process.platform === "linux"
        ? linuxGroupMembers(groupId)
        : macGroupMembers(groupId)
    },
    left({ tag, root }) {
      if (process.platform === "win32") return trackedLeft(tracked, { tag, root })
      const entry = `${WORLD_TAG}=${tag}`
      return process.platform === "linux" ? linuxLeft(entry, root) : macLeft(entry, root)
    },
    runUntil(request, abort) {
      return new Promise<RunResult>((resolve) => {
        const child = spawn(request.command, [...request.args], {
          cwd: request.cwd,
          env: { ...request.env, [WORLD_TAG]: request.tag },
          detached: true,
          stdio: [request.stdin === undefined ? "ignore" : "pipe", "pipe", "pipe"],
        })
        if (request.stdin !== undefined) {
          child.stdin?.on("error", () => {})
          child.stdin?.end(request.stdin)
        }
        const untrack = track(child, request)
        child.once("exit", untrack)
        let stdout = ""
        let stderr = ""
        child.stdout?.on("data", (chunk: Buffer) => {
          stdout = (stdout + chunk.toString("utf8")).slice(-OUTPUT_LIMIT)
        })
        child.stderr?.on("data", (chunk: Buffer) => {
          stderr = (stderr + chunk.toString("utf8")).slice(-OUTPUT_LIMIT)
        })
        const stop = () => {
          if (child.pid !== undefined) killGroup(child.pid, "SIGKILL")
        }
        if (abort.aborted) stop()
        abort.addEventListener("abort", stop, { once: true })
        child.once("error", (error) => {
          untrack()
          abort.removeEventListener("abort", stop)
          resolve({ status: null, stdout, stderr: `${stderr}${error.message}` })
        })
        child.once("close", (code) => {
          untrack()
          abort.removeEventListener("abort", stop)
          if (process.platform !== "win32" && child.pid !== undefined) {
            killGroup(child.pid, "SIGKILL")
          }
          resolve({ status: code, stdout, stderr })
        })
      })
    },
    run(command, args, env, tag) {
      const result = spawnSync(command, [...args], {
        env: { ...env, [WORLD_TAG]: tag },
        encoding: "utf8",
        maxBuffer: 256 * 1024 * 1024,
      })
      if (result.error) return { status: null, stdout: "", stderr: result.error.message }
      return { status: result.status, stdout: result.stdout, stderr: result.stderr }
    },
    openJsonRpc(request) {
      const child = spawn(request.command, [...request.args], {
        cwd: request.cwd,
        env: { ...request.env, [WORLD_TAG]: request.tag },
        detached: true,
        stdio: ["pipe", "pipe", "pipe"],
      })
      const untrack = track(child, request)
      child.once("exit", untrack)
      child.stderr?.resume()
      let buffer = ""
      let nextId = 0
      const pending = new Map<
        number,
        {
          resolve: (value: Record<string, unknown>) => void
          reject: (error: Error) => void
        }
      >()
      const failPending = (reason: string) => {
        for (const entry of pending.values()) entry.reject(new Error(reason))
        pending.clear()
      }
      child.stdout?.on("data", (chunk: Buffer) => {
        buffer += chunk.toString("utf8")
        for (let at = buffer.indexOf("\n"); at >= 0; at = buffer.indexOf("\n")) {
          const line = buffer.slice(0, at)
          buffer = buffer.slice(at + 1)
          if (!line.trim()) continue
          let message: Record<string, unknown>
          try {
            message = JSON.parse(line) as Record<string, unknown>
          } catch {
            continue
          }
          const id = typeof message.id === "number" ? message.id : undefined
          if (id !== undefined && message.method === undefined && pending.has(id)) {
            const waiter = pending.get(id)!
            pending.delete(id)
            waiter.resolve(message)
          } else if (id !== undefined && message.method !== undefined) {
            child.stdin?.write(
              JSON.stringify({
                jsonrpc: "2.0",
                id,
                error: { code: -32601, message: "not offered" },
              }) + "\n",
            )
          }
        }
      })
      child.once("error", (error) => {
        untrack()
        failPending(error.message)
      })
      child.once("close", (code) => {
        untrack()
        failPending(`json-rpc process exited (${code})`)
      })
      const close = () => {
        if (
          child.exitCode === null &&
          child.signalCode === null &&
          child.pid !== undefined
        ) {
          killGroup(child.pid, "SIGKILL")
        }
      }
      return {
        call(method, params, abort) {
          return new Promise<Record<string, unknown>>((resolve, reject) => {
            if (abort?.aborted) {
              reject(new Error(`${method} aborted`))
              return
            }
            const id = ++nextId
            const onAbort = () => {
              pending.delete(id)
              close()
              reject(new Error(`${method} aborted`))
            }
            abort?.addEventListener("abort", onAbort, { once: true })
            pending.set(id, {
              resolve: (value) => {
                abort?.removeEventListener("abort", onAbort)
                resolve(value)
              },
              reject: (error) => {
                abort?.removeEventListener("abort", onAbort)
                reject(error)
              },
            })
            child.stdin?.write(
              JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n",
            )
          })
        },
        close,
      }
    },
  }
}
