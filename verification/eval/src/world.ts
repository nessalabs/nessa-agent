import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync } from "node:fs"
import { randomBytes } from "node:crypto"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type {
  AgentHandle,
  Build,
  Capability,
  ClientGateway,
  ClockHandle,
  Faults,
  Person,
  PersonSpec,
  PreparedHarness,
  World as WorldApi,
  WarpKind,
  WorldOptions,
  WorldReport,
} from "./api.ts"
import { NotReachedError, UndeclaredError } from "./api.ts"
import { agentHandle } from "./agents.ts"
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
import { createSupervisor, type Supervisor } from "./supervisor.ts"
import { realTimer, type Timer } from "./time.ts"

export type WorldDependencies = {
  readonly processes: ProcessPort
  readonly timer: Timer
  readonly capabilities: CapabilityEnv
  readonly graceMs?: number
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
  if (options.people && Object.keys(options.people).length > 1) needs.push("people.many")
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

function person(
  name: string,
  spec: PersonSpec,
  gateway: ClientGateway | undefined,
): Person {
  return {
    name,
    admin: spec.admin,
    async request(path, init = {}) {
      if (!gateway) throw new NotReachedError(["world.local"])
      if (name !== "owner" || spec.admin !== true)
        throw new NotReachedError(["people.many"])
      const token = readFileSync(gateway.ownerTokenFile, "utf8").trim()
      const headers = new Headers(init.headers)
      headers.set("authorization", `Bearer ${token}`)
      return fetch(`${gateway.clientUrl}${path}`, { ...init, headers })
    },
  }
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

function realClock(): ClockHandle {
  return {
    kind: "real",
    warps: [],
    warp: async (kind) => {
      throw new UndeclaredError(WARP_NEED[kind])
    },
    bridge: async () => {},
  }
}

export async function startWorld(
  options: WorldOptions,
  dependencies: WorldDependencies = systemWorldDependencies(),
): Promise<OwnedWorld> {
  if (options.records && options.records.length > 0 && !options.gateway)
    throw new Error("record sources read a gateway, and the world starts none")
  const needs = impliedNeeds(options)
  const build = buildFor(needs)
  const present = detect(builtAs(dependencies.capabilities, build))
  const absent = missing(needs, present)
  if (absent.length > 0) throw new NotReachedError(absent)
  const clash = warpClash(needs)
  if (clash !== undefined) throw new NotReachedError(clash.warps, clash.reason)
  if (options.clock?.kind === "sim" && options.clock.reaches !== "gateway")
    throw new NotReachedError(
      [],
      `a warp reaches the gateway only: agents and windows do not acknowledge it yet (reaches: ${options.clock.reaches})`,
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
      await proxy?.close()
      await canary?.close()
      await prepared?.dispose()
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  }
  try {
    prepared = await options.gateway?.prepare({
      worldId: id,
      controlDir,
      build,
      run: (command, args, env) => dependencies.processes.run(command, args, env, id),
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
  const peopleSpecs: Readonly<Record<string, PersonSpec>> =
    options.people ?? (prepared ? { owner: { admin: true } } : {})
  const people = Object.fromEntries(
    Object.entries(peopleSpecs).map(([name, spec]) => [
      name,
      person(name, spec, gateway),
    ]),
  )
  let flagsSet: readonly string[] = []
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
    processes: () => supervisor.names(),
    kill: (name, signal) => supervisor.kill(name, signal),
    restart: (name) => supervisor.restart(name),
  }
  let stopping: Promise<WorldReport> | undefined
  const world: OwnedWorld = {
    id,
    controlDir,
    root,
    supervisor,
    gateway,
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
      ? gatedClock(simClock(control), needs)
      : realClock(),
    chaos: options.chaos ?? chaos.quiet(),
    person(name) {
      if (!Object.hasOwn(people, name))
        throw new Error(`the world has no person named ${name}`)
      return people[name]
    },
    agent(name): AgentHandle {
      if (!options.agents || !Object.hasOwn(options.agents, name))
        throw new Error(`the world has no agent named ${name}`)
      return agentHandle()
    },
    stop() {
      stopping ??= (async () => {
        try {
          return await supervisor.stop()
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
    started = await supervisor.start(processes)
  } catch (error) {
    await world.stop()
    throw error
  }
  if (!started) throw new WorldStartError(await world.stop())
  return world
}

export type World = WorldApi

export const World = { start: startWorld }
