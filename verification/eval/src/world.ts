import { mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs"
import { randomBytes } from "node:crypto"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type {
  AgentHandle,
  AgentLaunch,
  Capability,
  ClockHandle,
  Faults,
  GatewayServer,
  PreparedHarness,
  ProcessSpec,
  WindowEngine,
  World as WorldApi,
  WorldOptions,
  WorldReport,
} from "./api.ts"
import { NotReachedError } from "./api.ts"
import { AGENT_MODELS, agentHandle, agentLaunches, checkAgents } from "./agents.ts"
import { chaos } from "./chaos.ts"
import {
  detect,
  missing,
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
  if (options.agents && Object.keys(options.agents).length > 0) needs.push("agent.mock")
  if (options.agents && Object.values(options.agents).some((agent) => agent.native))
    needs.push("agent.mock.native")
  for (const agent of Object.values(options.agents ?? {}))
    if (agent.kind !== "codex" && Object.hasOwn(AGENT_MODELS, agent.kind))
      needs.push(`agent.mock.${agent.kind}`)
  if (options.people && Object.keys(options.people).length > 1) needs.push("people.many")
  if (
    options.people &&
    Object.values(options.people).some((spec) => roleOf(spec) === "admin")
  )
    needs.push("world.hosted")
  if (options.clock?.kind === "sim") needs.push("clock.warp.monotonic")
  if (options.metrics) needs.push("metrics")
  if (options.records && options.records.length > 0) needs.push("records.read")
  if (options.gateway)
    needs.push(...options.gateway.provides.filter((name) => name.startsWith("world.")))
  return [...new Set(needs)]
}

const notReached = (capability: Capability) => async (): Promise<never> => {
  throw new NotReachedError([capability])
}

function realClock(): ClockHandle {
  return {
    kind: "real",
    warp: async (kind) => {
      throw new NotReachedError([
        kind === "wall" ? "clock.warp.wall" : "clock.warp.monotonic",
      ])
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
  if (!gateway && impliedNeeds(options).some((need) => need.startsWith("world.window.")))
    throw new Error("a window opens on a gateway, and the world starts none")
  if (Object.keys(options.agents ?? {}).length > 0 && !gateway)
    throw new Error("agents run on a gateway, and the world starts none")
  checkAgents(options.agents ?? {})
  if (gateway) ownerOf(defaultPeople(options.people))
}

export async function startWorld(
  options: WorldOptions,
  dependencies: WorldDependencies = systemWorldDependencies(),
): Promise<OwnedWorld> {
  const present = detect(dependencies.capabilities)
  checkDeclaration(options)
  const needs = impliedNeeds(options)
  const engines = WINDOW_ENGINES.filter((engine) =>
    needs.includes(`world.window.${engine}`),
  )
  const specs = options.gateway ? defaultPeople(options.people) : (options.people ?? {})
  const absent = missing(needs, present)
  if (absent.length > 0) throw new NotReachedError(absent)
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
  let prepared: PreparedHarness | undefined
  const release = async () => {
    try {
      await prepared?.dispose()
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  }
  let launches: readonly AgentLaunch[]
  let handles: ReadonlyMap<string, AgentHandle>
  try {
    launches = await agentLaunches(options.agents ?? {}, root)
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
      ...(launches.length > 0 ? { agents: launches } : {}),
      ...(engines.length > 0 ? { webWindow: dependencies.capabilities.webWindow() } : {}),
      run: (command, args, env) => dependencies.processes.run(command, args, env, id),
    })
  } catch (error) {
    await release()
    throw error
  }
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
    gateway: prepared?.gateway,
    specs,
    windows: opened,
    engines,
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
  supervisor.watch((event) => {
    if (event.kind === "exited" && event.name === gatewayProcess) crowd.gatewayExited()
  })
  const runs = new Set<AbortController>()
  let ending = false
  const server: GatewayServer = {
    get directory() {
      if (!prepared) throw new NotReachedError(["world.local"])
      return prepared.gateway.directory
    },
    async restart(change = {}) {
      const command = prepared?.command
      if (!command) throw new NotReachedError(["world.local"])
      if (supervisor.child(command.process)?.exitStatus() === undefined)
        await supervisor.kill(command.process, "SIGTERM")
      await supervisor.restart(command.process, change)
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
    proxy: {
      delay: notReached("fault.proxy"),
      stall: notReached("fault.proxy"),
      drop: notReached("fault.proxy"),
      heal: notReached("fault.proxy"),
    },
    slowStore: {
      set: notReached("fault.slowStore"),
      clear: notReached("fault.slowStore"),
    },
    flags: { set: notReached("fault.flags"), clear: notReached("fault.flags") },
    processes: () =>
      supervisor
        .names()
        .filter((name) => !windowSpecs.some((spec) => spec.name === name)),
    kill: async (name, signal) => supervisor.kill(owned(name), signal),
    restart: async (name) => supervisor.restart(owned(name)),
  }
  let stopping: Promise<WorldReport> | undefined
  const world: OwnedWorld = {
    id,
    controlDir,
    root,
    supervisor,
    gateway: prepared?.gateway,
    server,
    records: createRecordReader(records),
    effects: present("effects.canary")
      ? effectsFile(join(controlDir, "effects.jsonl"))
      : NO_EFFECTS,
    metrics: { sample: notReached("metrics") },
    faults,
    clock: realClock(),
    chaos: options.chaos ?? chaos.quiet(),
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
    started = await supervisor.start([...(prepared?.processes ?? []), ...windowSpecs])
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
