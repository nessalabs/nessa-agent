import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync } from "node:fs"
import { randomBytes } from "node:crypto"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type {
  AgentHandle,
  Capability,
  ClockHandle,
  Faults,
  Person,
  PersonSpec,
  PreparedHarness,
  World as WorldApi,
  WorldOptions,
  WorldReport,
} from "./api.ts"
import { NotReachedError } from "./api.ts"
import { agentHandle } from "./agents.ts"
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
  if (options.metrics) needs.push("metrics")
  if (options.records && options.records.length > 0) needs.push("records.read")
  if (options.gateway)
    needs.push(...options.gateway.provides.filter((name) => name.startsWith("world.")))
  return [...new Set(needs)]
}

const notReached = (capability: Capability) => async (): Promise<never> => {
  throw new NotReachedError([capability])
}

function person(
  name: string,
  spec: PersonSpec,
  prepared: PreparedHarness | undefined,
): Person {
  return {
    name,
    admin: spec.admin,
    async request(path, init = {}) {
      if (!prepared) throw new NotReachedError(["world.local"])
      if (name !== "owner" || spec.admin !== true)
        throw new NotReachedError(["people.many"])
      const token = readFileSync(prepared.gateway.ownerTokenFile, "utf8").trim()
      const headers = new Headers(init.headers)
      headers.set("authorization", `Bearer ${token}`)
      return fetch(`${prepared.gateway.url}${path}`, { ...init, headers })
    },
  }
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

export async function startWorld(
  options: WorldOptions,
  dependencies: WorldDependencies = systemWorldDependencies(),
): Promise<OwnedWorld> {
  const present = detect(dependencies.capabilities)
  if (options.records && options.records.length > 0 && !options.gateway)
    throw new Error("record sources read a gateway, and the world starts none")
  const absent = missing(impliedNeeds(options), present)
  if (absent.length > 0) throw new NotReachedError(absent)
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
  try {
    prepared = await options.gateway?.prepare({
      worldId: id,
      controlDir,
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
  const peopleSpecs: Readonly<Record<string, PersonSpec>> =
    options.people ?? (prepared ? { owner: { admin: true } } : {})
  const people = Object.fromEntries(
    Object.entries(peopleSpecs).map(([name, spec]) => [
      name,
      person(name, spec, prepared),
    ]),
  )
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
    gateway: prepared?.gateway,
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
    started = await supervisor.start(prepared?.processes ?? [])
  } catch (error) {
    await world.stop()
    throw error
  }
  if (!started) throw new WorldStartError(await world.stop())
  return world
}

export type World = WorldApi

export const World = { start: startWorld }
