import { REPLICA_PROCESS } from "./pair.ts"
import { mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs"
import { randomBytes } from "node:crypto"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type {
  AgentHandle,
  AgentLaunch,
  Build,
  PauseGuard,
  Capability,
  ClientGateway,
  ClockHandle,
  Faults,
  GatewayServer,
  PreparedHarness,
  ProcessSpec,
  WindowEngine,
  World as WorldApi,
  WarpKind,
  WorldOptions,
  WorldReport,
} from "./api.ts"
import { NotReachedError, UndeclaredError } from "./api.ts"
import { AGENT_MODELS, agentHandle, agentLaunches, checkAgents } from "./agents.ts"
import { startCanary, type Canary } from "./canary.ts"
import { acknowledging, simClock } from "./clock.ts"
import { createControl, type Control } from "./control.ts"
import { startFaultProxy, type RunningProxy } from "./fault-proxy.ts"
import { chaos } from "./chaos.ts"
import {
  detect,
  type EvalFeature,
  missing,
  warpClash,
  registry,
  systemCapabilityEnv,
  type CapabilityEnv,
} from "./capabilities.ts"
import { systemProcesses, type ProcessPort } from "./process.ts"
import {
  createRecordReader,
  effectsFile,
  mergeRecordSources,
  NO_EFFECTS,
  noRecords,
} from "./records.ts"
import { STOP_GRACE_MS } from "./gateway-env.ts"
import { WorldStopping } from "./people.ts"
import { createPeople, defaultPeople, ownerOf, roleOf } from "./person.ts"
import { createSupervisor, type Supervisor } from "./supervisor.ts"
import { realTimer, type Timer } from "./time.ts"
import { browserProcess, WINDOW_ENGINES, windows as openWindows } from "./window.ts"

export type WorldDependencies = {
  readonly processes: ProcessPort
  readonly timer: Timer
  readonly capabilities: CapabilityEnv
  readonly graceMs?: number
  readonly host?: Readonly<Record<string, string | undefined>>
}

export function systemWorldDependencies(): WorldDependencies {
  return {
    processes: systemProcesses(),
    timer: realTimer(),
    capabilities: systemCapabilityEnv(),
  }
}

export class WorldStartError extends Error {
  readonly report: WorldReport

  constructor(report: WorldReport) {
    super(`could not start the world:\n${report.problems.join("\n")}`)
    this.name = "WorldStartError"
    this.report = report
  }
}

export type OwnedWorld = WorldApi & {
  readonly supervisor: Supervisor
  readonly root: string
}

const active = new Set<OwnedWorld>()

export function activeWorlds(): readonly OwnedWorld[] {
  return [...active]
}

export async function stopAllWorlds(): Promise<readonly WorldReport[]> {
  return Promise.all([...active].map((world) => world.stop()))
}

export function stopWorldsOnInterrupt(
  exit: (code: number) => void = (code) => process.exit(code),
): () => void {
  let interrupted = false
  const interrupt = (signal: NodeJS.Signals) => {
    if (interrupted) return
    interrupted = true
    process.stderr.write(`eval: ${signal}, stopping every world\n`)
    void stopAllWorlds().finally(() => exit(signal === "SIGINT" ? 130 : 143))
  }
  process.on("SIGINT", interrupt)
  process.on("SIGTERM", interrupt)
  return () => {
    process.off("SIGINT", interrupt)
    process.off("SIGTERM", interrupt)
  }
}

export function impliedNeeds(options: WorldOptions): readonly Capability[] {
  const needs: Capability[] = [...options.needs]
  const agentSpecs = Object.values(options.agents ?? {})
  const mockSpecs = agentSpecs.filter((agent) => agent.realCli !== true)
  if (mockSpecs.length > 0) needs.push("agent.mock")
  if (mockSpecs.some((agent) => agent.native)) needs.push("agent.mock.native")
  for (const agent of mockSpecs)
    if (agent.kind !== "codex" && Object.hasOwn(AGENT_MODELS, agent.kind))
      needs.push(`agent.mock.${agent.kind}`)
  if (agentSpecs.some((agent) => agent.realCli === true)) needs.push("agent.realCli")
  if (options.people && Object.keys(options.people).length > 1) needs.push("people.many")
  if (
    options.people &&
    Object.values(options.people).some((spec) => roleOf(spec) === "admin")
  )
    needs.push("world.hosted")
  if (options.clock?.kind === "sim") needs.push("clock.warp.monotonic")
  if (options.clock?.kind === "sim" && options.clock.jitter) needs.push("clock.jitter")
  if (options.metrics) needs.push("metrics")
  if (options.records && options.records.length > 0) needs.push("records.read")
  if (options.gateway)
    needs.push(...options.gateway.provides.filter((name) => name.startsWith("world.")))
  return [...new Set(needs)]
}

export function evalFeatures(needs: readonly Capability[]): readonly EvalFeature[] {
  return [
    ...new Set(
      needs.flatMap((need) => {
        const feature = registry[need].evalFeature
        return feature === undefined ? [] : [feature]
      }),
    ),
  ]
}

export function builtAs(env: CapabilityEnv, build: Build): CapabilityEnv {
  return build === "eval"
    ? { ...env, gatewayBinary: () => env.gatewayBinary("eval") }
    : env
}

export function buildFor(needs: readonly Capability[]): Build {
  return evalFeatures(needs).length > 0 ? "eval" : "stress"
}

async function changeFaults(
  control: Control,
  change: (current: Readonly<Record<string, unknown>>) => Record<string, unknown>,
): Promise<void> {
  const faults = control.faults(change)
  await control.everyone({ clock: control.applied().clock, faults })
}

const undeclared = (capability: Capability) => async (): Promise<never> => {
  throw new UndeclaredError(capability)
}

function without(name: string) {
  return (current: Readonly<Record<string, unknown>>) =>
    Object.fromEntries(Object.entries(current).filter(([key]) => key !== name))
}

const WARP_NEED: Readonly<Record<WarpKind, Capability>> = {
  monotonic: "clock.warp.monotonic",
  wall: "clock.warp.wall",
}

export function gatedClock(
  clock: ClockHandle,
  needs: readonly Capability[],
): ClockHandle {
  const warps = clock.warps.filter((kind) => needs.includes(WARP_NEED[kind]))
  return {
    kind: clock.kind,
    warps,
    wallNow: () => clock.wallNow(),
    warp: async (kind, ms) => {
      if (!warps.includes(kind)) throw new UndeclaredError(WARP_NEED[kind])
      await clock.warp(kind, ms)
    },
    bridge: async (page) => {
      if (!needs.includes("clock.window")) throw new UndeclaredError("clock.window")
      await clock.bridge(page)
    },
  }
}

function realClock(timer: Timer): ClockHandle {
  return {
    kind: "real",
    warps: [],
    wallNow: () => (timer.wallNow ? timer.wallNow() : timer.now()),
    warp: async (kind) => {
      throw new UndeclaredError(WARP_NEED[kind])
    },
    bridge: async () => {},
  }
}

async function withinLimit(
  work: Promise<void>,
  ms: number,
  timer: Timer,
): Promise<boolean> {
  const abort = new AbortController()
  try {
    return await Promise.race([
      work.then(() => true),
      timer.sleep(ms, abort.signal).then(() => false),
    ])
  } finally {
    abort.abort()
  }
}

function describeError(error: unknown): string {
  if (!(error instanceof Error)) return String(error)
  const code = (error as { code?: unknown }).code
  return typeof code === "string" ? `${error.message} (${code})` : error.message
}

export function checkDeclaration(options: WorldOptions): void {
  const gateway = options.gateway !== undefined
  if (options.records && options.records.length > 0 && !gateway)
    throw new Error("record sources read a gateway, and the world starts none")
  if (options.needs.includes("fault.proxy") && !gateway)
    throw new Error(
      "the fault proxy stands in front of a gateway, and the world starts none",
    )
  if (!gateway && impliedNeeds(options).some((need) => need.startsWith("world.window.")))
    throw new Error("a window opens on a gateway, and the world starts none")
  if (
    options.needs.includes("world.window.host") &&
    !WINDOW_ENGINES.some((engine) => options.needs.includes(`world.window.${engine}`))
  )
    throw new Error(
      'a desktop host is a window\'s: declare needs: ["world.window.chromium"] (or webkit) beside "world.window.host"',
    )
  if (options.needs.includes("people.window") && !gateway)
    throw new Error("a person's window opens on a gateway, and the world starts none")
  if (
    options.gateway !== undefined &&
    options.gateway.name !== "hosted" &&
    Object.values(options.people ?? {}).some((spec) => roleOf(spec) === "admin")
  )
    throw new Error(
      "an admin other than the owner exists only on a hosted gateway: use gateway.hosted()",
    )
  if (Object.keys(options.agents ?? {}).length > 0 && !gateway)
    throw new Error("agents run on a gateway, and the world starts none")
  checkAgents(options.agents ?? {})
  if (gateway) ownerOf(defaultPeople(options.people))
}

export async function startWorld(
  options: WorldOptions,
  dependencies: WorldDependencies = systemWorldDependencies(),
): Promise<OwnedWorld> {
  checkDeclaration(options)
  if (options.clock?.kind === "sim" && options.clock.reaches !== "gateway")
    throw new NotReachedError(
      [],
      `a warp reaches the gateway only: agents and windows do not acknowledge it yet (reaches: ${options.clock.reaches})`,
    )
  const needs = impliedNeeds(options)
  const build = buildFor(needs)
  const present = detect(builtAs(dependencies.capabilities, build))
  const absent = missing(needs, present)
  if (absent.length > 0) throw new NotReachedError(absent)
  const clash = warpClash(needs)
  if (clash !== undefined) throw new NotReachedError(clash.warps, clash.reason)
  const engines = WINDOW_ENGINES.filter((engine) =>
    needs.includes(`world.window.${engine}`),
  )
  const specs = options.gateway ? defaultPeople(options.people) : (options.people ?? {})
  const executables = new Map(
    engines.map((engine): [WindowEngine, string] => {
      const found = dependencies.capabilities.browserExecutable(engine)
      if ("error" in found) throw new NotReachedError([`world.window.${engine}`])
      return [engine, found.found]
    }),
  )
  const id = `eval-${process.pid}-${randomBytes(6).toString("hex")}`
  const root = realpathSync(mkdtempSync(join(tmpdir(), "nessa-eval-")))
  const controlDir = join(root, "control")
  mkdirSync(controlDir)
  const supervisor = createSupervisor({
    worldId: id,
    processes: dependencies.processes,
    timer: dependencies.timer,
    graceMs: dependencies.graceMs,
    root,
  })
  const control = createControl(controlDir, dependencies.timer)
  if (options.clock?.kind === "sim" && options.clock.jitter) {
    const jitter = options.clock.jitter
    control.faults((current) => ({ ...current, jitter }))
  }
  let prepared: PreparedHarness | undefined
  let proxy: RunningProxy | undefined
  let canary: Canary | undefined
  const release = async () => {
    try {
      const results = await Promise.allSettled([
        proxy?.close(),
        canary?.close(),
        prepared?.dispose(),
      ])
      const failed = results.find(
        (result): result is PromiseRejectedResult => result.status === "rejected",
      )
      if (failed !== undefined) throw failed.reason
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  }
  let launches: readonly AgentLaunch[]
  let handles: ReadonlyMap<string, AgentHandle>
  try {
    launches = await agentLaunches(
      options.agents ?? {},
      root,
      dependencies.capabilities.repoRoot,
    )
    handles = new Map(
      await Promise.all(
        launches.map(async (launch): Promise<[string, AgentHandle]> => [
          launch.name,
          await agentHandle(launch, (capability) => needs.includes(capability)),
        ]),
      ),
    )
    prepared = await options.gateway?.prepare({
      worldId: id,
      controlDir,
      build,
      ...(launches.length > 0 ? { agents: launches } : {}),
      ...(engines.length > 0 ? { webWindow: dependencies.capabilities.webWindow() } : {}),
      run: (command, args, env) => dependencies.processes.run(command, args, env, id),
      runUntil: (command, args, env, abort) =>
        dependencies.processes.runUntil({ command, args, env, tag: id }, abort),
    })
    if (prepared && needs.includes("fault.proxy")) {
      const target = new URL(prepared.gateway.url)
      proxy = await startFaultProxy(
        { host: target.hostname, port: Number(target.port) },
        dependencies.timer,
      )
    }
    if (needs.includes("effects.canary"))
      canary = await startCanary(root, join(controlDir, "effects.jsonl"))
  } catch (error) {
    await release()
    throw error
  }
  const gateway: ClientGateway | undefined = prepared && {
    ...prepared.gateway,
    clientUrl: proxy?.url ?? prepared.gateway.url,
  }
  const features = evalFeatures(needs)
  const processes = (prepared?.processes ?? []).map((spec) =>
    spec.acknowledges ? acknowledging(spec, control, features) : spec,
  )
  let records = noRecords
  try {
    const harness = prepared
    if (harness)
      records = mergeRecordSources([
        harness.records,
        ...(options.records ?? []).map((source) => source(harness.gateway)),
      ])
  } catch (error) {
    await release()
    throw error
  }
  let flagsSet: readonly string[] = []
  const gatewayProcess = prepared?.command?.process
  const windowSpecs: ProcessSpec[] = engines.map((engine: WindowEngine) =>
    browserProcess({
      engine,
      executable: executables.get(engine) as string,
      root,
      controlDir,
      needs: gatewayProcess === undefined ? [] : [gatewayProcess],
      host: dependencies.host ?? process.env,
      timer: dependencies.timer,
    }),
  )
  const opened = openWindows(controlDir)
  const crowd = createPeople({
    worldId: id,
    gateway: gateway && { ...gateway, url: gateway.clientUrl },
    specs,
    windows: opened,
    engines,
    host: needs.includes("world.window.host"),
    peopleWindow: needs.includes("people.window"),
    ...(prepared?.issuePerson
      ? {
          issuePerson: (name, role) =>
            prepared.issuePerson!(name, role, prepared.gateway.url),
        }
      : {}),
    loginLink: async () => {
      const gateway = prepared?.gateway
      if (gateway === undefined) throw new NotReachedError(["world.local"])
      const printed = await server.run([
        "web",
        "link",
        "--credential-file",
        gateway.ownerTokenFile,
      ])
      if (printed.status !== 0)
        throw new Error(`nessa web link failed: ${printed.stderr.trim()}`)
      return printed.stdout.trim()
    },
    timer: dependencies.timer,
  })
  const people = crowd.people
  const pauseGuards = new Map<string, PauseGuard>()
  supervisor.watch((event) => {
    if (event.kind === "exited") pauseGuards.delete(event.name)
    if (event.kind === "exited" && event.name === gatewayProcess) crowd.gatewayExited()
    if (event.kind === "exited" && event.name.startsWith(REPLICA_PROCESS))
      crowd.replicaExited(event.name.slice(REPLICA_PROCESS.length))
  })
  const runs = new Set<AbortController>()
  let ending = false
  const server: GatewayServer = {
    get directory() {
      if (!prepared) throw new NotReachedError(["world.local"])
      return prepared.gateway.directory
    },
    get namespace() {
      if (!prepared) throw new NotReachedError(["world.local"])
      return prepared.gateway.namespace
    },
    async restart(change = {}) {
      const command = prepared?.command
      if (!command) throw new NotReachedError(["world.local"])
      if (supervisor.child(command.process)?.exitStatus() === undefined)
        await supervisor.kill(command.process, "SIGTERM")
      if (change.whileStopped) await change.whileStopped()
      await supervisor.restart(command.process, change)
    },
    output() {
      const command = prepared?.command
      if (!command) throw new NotReachedError(["world.local"])
      return supervisor.child(command.process)?.output() ?? ""
    },
    async run(args, runOptions = {}) {
      const command = prepared?.command
      if (!command) throw new NotReachedError(["world.local"])
      if (ending) throw new WorldStopping()
      const abort = new AbortController()
      runs.add(abort)
      const limit = new AbortController()
      void dependencies.timer
        .sleep(runOptions.timeoutMs ?? 30_000, limit.signal)
        .then(() => {
          if (!limit.signal.aborted) abort.abort()
        })
      try {
        return await dependencies.processes.runUntil(
          {
            command: command.executable,
            args,
            env: { ...command.env, ...runOptions.env },
            tag: id,
          },
          abort.signal,
        )
      } finally {
        limit.abort()
        runs.delete(abort)
      }
    },
  }
  const owned = (name: string) => {
    if (windowSpecs.some((spec) => spec.name === name))
      throw new Error(
        `${name} is the world's window browser, not a process a fault may stop`,
      )
    return name
  }
  const faults: Faults = {
    proxy: proxy?.controls ?? {
      delay: undeclared("fault.proxy"),
      stall: undeclared("fault.proxy"),
      drop: undeclared("fault.proxy"),
      heal: undeclared("fault.proxy"),
    },
    slowStore: needs.includes("fault.slowStore")
      ? {
          set: ({ seed, maxMs }) =>
            changeFaults(control, (current) => ({
              ...current,
              slowStore: { seed, maxMs },
            })),
          clear: () => changeFaults(control, without("slowStore")),
        }
      : { set: undeclared("fault.slowStore"), clear: undeclared("fault.slowStore") },
    jitter: needs.includes("clock.jitter")
      ? {
          set: (jitter) => changeFaults(control, (current) => ({ ...current, jitter })),
          clear: () => changeFaults(control, without("jitter")),
        }
      : { set: undeclared("clock.jitter"), clear: undeclared("clock.jitter") },
    flags: needs.includes("fault.flags")
      ? {
          set: async (flags) => {
            try {
              await changeFaults(control, (current) => ({
                ...current,
                flags: [...flags],
              }))
              flagsSet = [...flags]
            } catch (error) {
              await changeFaults(control, (current) => ({ ...current, flags: flagsSet }))
              throw error
            }
          },
          clear: async () => {
            await changeFaults(control, without("flags"))
            flagsSet = []
          },
        }
      : { set: undeclared("fault.flags"), clear: undeclared("fault.flags") },
    processes: () =>
      supervisor
        .names()
        .filter((name) => !windowSpecs.some((spec) => spec.name === name)),
    kill: async (name, signal) => supervisor.kill(owned(name), signal),
    pause: async (name) => {
      const target = owned(name)
      supervisor.pause(target)
      try {
        const guard = await prepared?.pausing?.(target)
        if (guard !== undefined) pauseGuards.set(target, guard)
      } catch (error) {
        try {
          supervisor.resume(target)
        } catch {
          throw error
        }
        throw error
      }
    },
    resume: async (name) => {
      const target = owned(name)
      await pauseGuards.get(target)?.()
      supervisor.resume(target)
      pauseGuards.delete(target)
    },
    exited: (name, abort) => supervisor.exited(owned(name), abort),
    restart: async (name) => supervisor.restart(owned(name)),
  }
  let stopping: Promise<WorldReport> | undefined
  const world: OwnedWorld = {
    id,
    controlDir,
    root,
    supervisor,
    gateway,
    server,
    records: createRecordReader(records),
    effects: canary
      ? effectsFile(join(controlDir, "effects.jsonl"), {
          endpoints: { mcpUrl: canary.mcpUrl, watched: canary.watched },
          scan: canary.scan,
        })
      : NO_EFFECTS,
    metrics: { sample: undeclared("metrics") },
    faults,
    clock: needs.some(
      (need) => need === "clock.warp.monotonic" || need === "clock.warp.wall",
    )
      ? gatedClock(simClock(control, dependencies.timer), needs)
      : realClock(dependencies.timer),
    chaos: options.chaos ?? chaos.quiet(),
    groupRuns: (groupId) => dependencies.processes.groupMembers(groupId).length > 0,
    person(name) {
      if (!Object.hasOwn(people, name))
        throw new Error(`the world has no person named ${name}`)
      return people[name]
    },
    agent(name): AgentHandle {
      const handle = handles.get(name)
      if (handle === undefined) throw new Error(`the world has no agent named ${name}`)
      return handle
    },
    stop() {
      stopping ??= (async () => {
        try {
          ending = true
          for (const abort of runs) abort.abort()
          crowd.stop()
          const closed = await withinLimit(
            opened.close(),
            STOP_GRACE_MS,
            dependencies.timer,
          )
          if (!closed)
            supervisor.fail(`the windows did not close within ${STOP_GRACE_MS} ms`)
          const report = await supervisor.stop()
          await crowd.drained()
          return report
        } finally {
          active.delete(world)
          await release()
        }
      })()
      return stopping
    },
  }
  active.add(world)
  let started: boolean
  try {
    started = await supervisor.start([...processes, ...windowSpecs])
  } catch (error) {
    await world.stop()
    throw error
  }
  if (!started) throw new WorldStartError(await world.stop())
  if (options.people !== undefined && prepared) {
    try {
      await crowd.issue()
    } catch (error) {
      supervisor.fail(
        `could not start: the people could not sign in: ${describeError(error)}`,
      )
      throw new WorldStartError(await world.stop())
    }
  }
  return world
}

export type World = WorldApi

export const World = { start: startWorld }
