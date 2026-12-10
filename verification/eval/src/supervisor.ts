import type { ChildProcessHandle, ExitStatus, ProcessSpec, WorldReport } from "./api.ts"
import { STOP_GRACE_MS, STOP_KILL_WAIT_MS } from "./gateway-env.ts"
import type { ProcessPort } from "./process.ts"
import type { Timer } from "./time.ts"

export type SupervisorPhase = "starting" | "checking" | "ending" | "done"

export type SupervisorEvent =
  | { readonly kind: "started"; readonly name: string; readonly pid: number }
  | {
      readonly kind: "stopRequested"
      readonly name: string
      readonly signal: NodeJS.Signals
    }
  | {
      readonly kind: "killRequested"
      readonly name: string
      readonly signal: NodeJS.Signals
    }
  | { readonly kind: "escalated"; readonly name: string }
  | { readonly kind: "paused"; readonly name: string }
  | { readonly kind: "resumed"; readonly name: string }
  | {
      readonly kind: "exited"
      readonly name: string
      readonly status: ExitStatus
      readonly planned: boolean
    }
  | { readonly kind: "leaked"; readonly pid: number; readonly command: string }

export type SpecChange = {
  readonly args?: readonly string[]
  readonly env?: Readonly<Record<string, string>>
}

type Request = {
  readonly signals: Set<NodeJS.Signals>
}

type Resource = {
  readonly base: ProcessSpec
  spec: ProcessSpec
  state: "none" | "up" | "dead" | "stopped"
  child: ChildProcessHandle | undefined
  request: Request | undefined
  leaseCut: boolean
  paused: boolean
}

export type SupervisorOptions = {
  readonly worldId: string
  readonly processes: ProcessPort
  readonly timer: Timer
  readonly graceMs?: number
  readonly killWaitMs?: number
  readonly stopLimitMs?: number
  readonly settleMs?: number
  readonly startTimeoutMs?: number
  readonly root?: string
}

export type Supervisor = {
  readonly worldId: string
  phase(): SupervisorPhase
  events(): readonly SupervisorEvent[]
  problems(): readonly string[]
  start(specs: readonly ProcessSpec[]): Promise<boolean>
  child(name: string): ChildProcessHandle | undefined
  names(): readonly string[]
  kill(name: string, signal?: NodeJS.Signals): Promise<ExitStatus>
  pause(name: string): void
  resume(name: string): void
  exited(name: string, abort: AbortSignal): Promise<ProcessExit>
  restart(name: string, change?: SpecChange): Promise<void>
  watch(listener: (event: SupervisorEvent) => void): () => void
  fail(problem: string): void
  stop(): Promise<WorldReport>
}

export type ProcessExit = { readonly status: ExitStatus; readonly planned: boolean }

export function describeExit(status: ExitStatus): string {
  if (status.signal) return `signal ${status.signal}`
  if (status.code === null) return "no exit status"
  return `exit status ${status.code}`
}

export function dependencyOrder(specs: readonly ProcessSpec[]): readonly ProcessSpec[] {
  const byName = new Map<string, ProcessSpec>()
  for (const spec of specs) {
    if (byName.has(spec.name)) throw new Error(`two processes are named ${spec.name}`)
    byName.set(spec.name, spec)
  }
  const ordered: ProcessSpec[] = []
  const placed = new Set<string>()
  const visiting = new Set<string>()
  const visit = (spec: ProcessSpec) => {
    if (placed.has(spec.name)) return
    if (visiting.has(spec.name)) throw new Error(`dependency cycle through ${spec.name}`)
    visiting.add(spec.name)
    for (const need of spec.needs) {
      const dependency = byName.get(need)
      if (!dependency)
        throw new Error(`${spec.name} needs ${need}, which the world does not start`)
      visit(dependency)
    }
    visiting.delete(spec.name)
    placed.add(spec.name)
    ordered.push(spec)
  }
  for (const spec of specs) visit(spec)
  return ordered
}

export function stopLimit(
  specs: readonly ProcessSpec[],
  graceMs: number,
  killWaitMs: number,
): number {
  const ordered = dependencyOrder(specs)
  const round = new Map<string, number>()
  for (const spec of [...ordered].reverse()) {
    const after = ordered
      .filter((other) => other.needs.includes(spec.name))
      .map((other) => round.get(other.name) as number)
    round.set(spec.name, after.length === 0 ? 0 : Math.max(...after) + 1)
  }
  const longest = new Map<number, number>()
  for (const spec of ordered) {
    const at = round.get(spec.name) as number
    longest.set(at, Math.max(longest.get(at) ?? 0, spec.graceMs ?? graceMs))
  }
  let total = 0
  for (const grace of longest.values()) total += grace + killWaitMs
  return Math.max(total, graceMs + killWaitMs)
}

export function createSupervisor(options: SupervisorOptions): Supervisor {
  const { worldId, processes, timer, root } = options
  const graceMs = options.graceMs ?? STOP_GRACE_MS
  const killWaitMs = options.killWaitMs ?? STOP_KILL_WAIT_MS
  const settleMs = options.settleMs ?? 300
  const startTimeoutMs = options.startTimeoutMs ?? 60_000
  const resources = new Map<string, Resource>()
  const log: SupervisorEvent[] = []
  const listeners = new Set<(event: SupervisorEvent) => void>()
  const record = (event: SupervisorEvent) => {
    log.push(event)
    for (const listener of listeners) listener(event)
  }
  const found: string[] = []
  let current: SupervisorPhase = "starting"
  let startBroken: (() => void) | undefined
  let stopping: Promise<WorldReport> | undefined

  const ask = (owner: Resource, signal: NodeJS.Signals): Request => {
    const request = owner.request ?? { signals: new Set<NodeJS.Signals>() }
    request.signals.add(signal)
    owner.request = request
    return request
  }

  const left = () => processes.left({ tag: worldId, root })

  const live = (resource: Resource) =>
    resource.state === "up" || resource.state === "dead"
  const dependents = (name: string) =>
    [...resources.values()].filter((resource) => resource.spec.needs.includes(name))

  const resource = (name: string) => {
    const found = resources.get(name)
    if (!found) throw new Error(`the world owns no process named ${name}`)
    return found
  }

  const onExit = (owner: Resource, child: ChildProcessHandle, status: ExitStatus) => {
    if (owner.child !== child) return
    const request = owner.request
    const plannedStop =
      current !== "starting" &&
      owner.leaseCut &&
      status.code !== null &&
      (owner.spec.plannedCodes ?? []).includes(status.code)
    const planned =
      plannedStop ||
      (request !== undefined &&
        ((status.signal !== null && request.signals.has(status.signal)) ||
          status.code === 0 ||
          (process.platform === "win32" && status.signal === null)))
    owner.request = undefined
    owner.paused = false
    if (owner.state === "up") owner.state = "dead"
    record({ kind: "exited", name: owner.spec.name, status, planned })
    if (planned) return
    const tail = child.output().slice(-2_000)
    if (current === "starting") {
      found.push(
        `could not start: ${owner.spec.name} exited (${describeExit(status)})\n${tail}`,
      )
      startBroken?.()
    } else {
      found.push(
        `unplanned exit of ${owner.spec.name} (${describeExit(status)})\n${tail}`,
      )
    }
  }

  const waitExit = async (child: ChildProcessHandle, ms: number) => {
    const abort = new AbortController()
    try {
      return await Promise.race([
        child.exited.then(() => true),
        timer.sleep(ms, abort.signal).then(() => false),
      ])
    } finally {
      abort.abort()
    }
  }

  const wake = (owner: Resource, child: ChildProcessHandle) => {
    if (!owner.paused) return
    owner.paused = false
    processes.signalGroup(child.pid, "SIGCONT")
    record({ kind: "resumed", name: owner.spec.name })
  }

  const launch = async (owner: Resource) => {
    owner.leaseCut = false
    owner.paused = false
    const spec = owner.spec
    const child = processes.spawn({
      command: spec.command,
      args: spec.args,
      env: spec.env,
      cwd: spec.cwd,
      tag: worldId,
      ...(spec.holdStdin ? { holdStdin: true } : {}),
    })
    owner.child = child
    owner.state = "up"
    owner.request = undefined
    record({ kind: "started", name: spec.name, pid: child.pid })
    void child.exited.then((status) => onExit(owner, child, status))
    const abort = new AbortController()
    const broken = new Promise<null>((resolve) => {
      startBroken = () => resolve(null)
    })
    try {
      const outcome = await Promise.race([
        spec.ready(child, abort.signal).then(() => undefined),
        child.exited.then(() => null),
        broken,
        timer
          .sleep(spec.startTimeoutMs ?? startTimeoutMs, abort.signal)
          .then(() => (abort.signal.aborted ? undefined : "was not ready in time")),
      ])
      if (typeof outcome === "string")
        found.push(
          `could not start: ${spec.name} ${outcome}\n${child.output().slice(-2_000)}`,
        )
    } catch (error) {
      found.push(
        `could not start: ${spec.name}: ${(error as Error).message}\n${child.output().slice(-2_000)}`,
      )
    } finally {
      startBroken = undefined
      abort.abort()
    }
  }

  const stopOne = async (owner: Resource) => {
    const child = owner.child
    if (!child) {
      owner.state = "stopped"
      return
    }
    if (owner.state === "up" && child.exitStatus() === undefined) {
      const signal = owner.spec.stopSignal ?? "SIGTERM"
      const request = ask(owner, signal)
      record({ kind: "stopRequested", name: owner.spec.name, signal })
      processes.signalGroup(child.pid, signal)
      wake(owner, child)
      if (!(await waitExit(child, owner.spec.graceMs ?? graceMs))) {
        record({ kind: "escalated", name: owner.spec.name })
        request.signals.add("SIGKILL")
        processes.signalGroup(child.pid, "SIGKILL")
        if (!(await waitExit(child, killWaitMs)))
          found.push(
            `could not stop ${owner.spec.name} (pid ${child.pid}) even with SIGKILL`,
          )
      }
    }
    processes.signalGroup(child.pid, "SIGKILL")
    await endLeft(owner)
    owner.state = "stopped"
  }

  const endLeft = async (owner: Resource) => {
    const kept = new Set(owner.spec.leaves?.() ?? [])
    const ours = () => left().filter((entry) => kept.has(entry.pid))
    if (ours().length === 0) return
    for (const entry of ours()) processes.signal(entry.pid, "SIGTERM")
    const deadline = timer.now() + (owner.spec.graceMs ?? graceMs)
    while (ours().length > 0 && timer.now() < deadline) await timer.sleep(25)
    for (const entry of ours()) processes.signal(entry.pid, "SIGKILL")
    const killDeadline = timer.now() + killWaitMs
    while (ours().length > 0 && timer.now() < killDeadline) await timer.sleep(25)
  }

  const sweep = async () => {
    const deadline = timer.now() + settleMs
    let running = left()
    while (running.length > 0 && timer.now() < deadline) {
      await timer.sleep(25)
      running = left()
    }
    if (running.length === 0) return
    for (const escaped of running) {
      record({ kind: "leaked", pid: escaped.pid, command: escaped.command })
      found.push(
        `process left running after the world stopped: pid ${escaped.pid} ${escaped.command}`,
      )
      processes.signal(escaped.pid, "SIGKILL")
    }
    const cleanDeadline = timer.now() + killWaitMs
    while (left().length > 0 && timer.now() < cleanDeadline) await timer.sleep(25)
    const stuck = left()
    if (stuck.length > 0)
      found.push(
        `could not clean up: ${stuck.map((entry) => entry.pid).join(", ")} still running`,
      )
  }

  const end = async (): Promise<WorldReport> => {
    current = "ending"
    for (;;) {
      const ready = [...resources.values()].filter(
        (owner) =>
          live(owner) &&
          dependents(owner.spec.name).every((dependent) => !live(dependent)),
      )
      if (ready.length === 0) break
      await Promise.all(ready.map(stopOne))
    }
    for (const owner of resources.values())
      if (owner.state === "none") owner.state = "stopped"
    await sweep()
    current = "done"
    return { verdict: found.length === 0 ? "pass" : "fail", problems: [...found] }
  }

  const limit = () =>
    options.stopLimitMs ??
    stopLimit(
      [...resources.values()].map((owner) => owner.spec),
      graceMs,
      killWaitMs,
    )

  const halt = async (stopLimitMs: number): Promise<WorldReport> => {
    found.push(
      `the world did not stop within ${stopLimitMs} ms; killed every process it owns`,
    )
    const running = [...resources.values()].filter(
      (owner) => owner.child !== undefined && owner.child.exitStatus() === undefined,
    )
    for (const owner of running) {
      ask(owner, "SIGKILL")
      record({ kind: "escalated", name: owner.spec.name })
      processes.signalGroup((owner.child as ChildProcessHandle).pid, "SIGKILL")
    }
    await Promise.all(
      running.map(async (owner) => {
        const child = owner.child as ChildProcessHandle
        if (!(await waitExit(child, killWaitMs)))
          found.push(
            `could not stop ${owner.spec.name} (pid ${child.pid}) even with SIGKILL`,
          )
      }),
    )
    for (const owner of resources.values()) owner.state = "stopped"
    await sweep()
    current = "done"
    return { verdict: "fail", problems: [...found] }
  }

  const bounded = async (): Promise<WorldReport> => {
    const stopLimitMs = limit()
    const ending = end()
    ending.catch(() => {})
    const abort = new AbortController()
    try {
      const report = await Promise.race([
        ending,
        timer.sleep(stopLimitMs, abort.signal).then(() => undefined),
      ])
      return report ?? (await halt(stopLimitMs))
    } finally {
      abort.abort()
    }
  }

  return {
    worldId,
    phase: () => current,
    events: () => [...log],
    problems: () => [...found],
    child: (name) => resources.get(name)?.child,
    names: () => [...resources.keys()],
    async start(specs) {
      if (current !== "starting" || resources.size > 0)
        throw new Error("a world starts once")
      const ordered = dependencyOrder(specs)
      for (const spec of ordered)
        resources.set(spec.name, {
          base: spec,
          spec,
          state: "none",
          child: undefined,
          request: undefined,
          leaseCut: false,
          paused: false,
        })
      const ended = () =>
        found.length > 0 || current !== "starting" || stopping !== undefined
      for (const spec of ordered) {
        if (ended()) break
        await launch(resource(spec.name))
      }
      if (ended()) return false
      current = "checking"
      return true
    },
    async kill(name, signal = "SIGKILL") {
      const owner = resource(name)
      const child = owner.child
      if (current !== "checking" || owner.state !== "up" || !child)
        throw new Error(`${name} is not running in a checking world`)
      if (name.startsWith("link-"))
        for (const dependent of dependents(name)) dependent.leaseCut = true
      const request = ask(owner, signal)
      record({ kind: "killRequested", name, signal })
      processes.signalGroup(child.pid, signal)
      wake(owner, child)
      if (!(await waitExit(child, owner.spec.graceMs ?? graceMs))) {
        record({ kind: "escalated", name })
        request.signals.add("SIGKILL")
        processes.signalGroup(child.pid, "SIGKILL")
        if (!(await waitExit(child, killWaitMs)))
          throw new Error(`could not kill ${name} (pid ${child.pid}) even with SIGKILL`)
      }
      processes.signalGroup(child.pid, "SIGKILL")
      return child.exited
    },
    pause(name) {
      const owner = resource(name)
      const child = owner.child
      if (current !== "checking" || owner.state !== "up" || !child || owner.paused)
        throw new Error(`${name} is not running unpaused in a checking world`)
      owner.leaseCut = true
      owner.paused = true
      processes.signalGroup(child.pid, "SIGSTOP")
      record({ kind: "paused", name })
    },
    resume(name) {
      const owner = resource(name)
      const child = owner.child
      if (current !== "checking" || owner.state !== "up" || !child || !owner.paused)
        throw new Error(`${name} is not paused in a checking world`)
      wake(owner, child)
    },
    exited(name, abort) {
      const owner = resource(name)
      const last = log.findLast(
        (event): event is Extract<SupervisorEvent, { kind: "exited" }> =>
          event.kind === "exited" && event.name === name,
      )
      if (owner.state !== "up" && last !== undefined)
        return Promise.resolve({ status: last.status, planned: last.planned })
      if (owner.state !== "up")
        return Promise.reject(new Error(`${name} has not run, so it has no exit`))
      return new Promise<ProcessExit>((resolve, reject) => {
        const stop = () => {
          off()
          reject(new Error(`stopped waiting for ${name} to exit`))
        }
        const off = (() => {
          const listener = (event: SupervisorEvent) => {
            if (event.kind !== "exited" || event.name !== name) return
            off()
            abort.removeEventListener("abort", stop)
            resolve({ status: event.status, planned: event.planned })
          }
          listeners.add(listener)
          return () => listeners.delete(listener)
        })()
        if (abort.aborted) stop()
        else abort.addEventListener("abort", stop, { once: true })
      })
    },
    async restart(name, change) {
      const owner = resource(name)
      if (current !== "checking" || owner.state !== "dead")
        throw new Error(
          `${name} can be restarted only after it exited in a checking world`,
        )
      const missing = owner.spec.needs.filter((need) => resource(need).state !== "up")
      if (missing.length > 0)
        throw new Error(`${name} needs ${missing.join(", ")} running to restart`)
      if (change !== undefined)
        owner.spec = {
          ...owner.base,
          args: [...owner.base.args, ...(change.args ?? [])],
          env: { ...owner.base.env, ...change.env },
        }
      const before = found.length
      await launch(owner)
      if (found.length > before) throw new Error(found.slice(before).join("\n"))
    },
    watch(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    fail(problem) {
      found.push(problem)
    },
    stop() {
      stopping ??= bounded()
      return stopping
    },
  }
}
