import { existsSync, readdirSync, readFileSync } from "node:fs"
import { createRequire } from "node:module"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { AGENT_HANDLES } from "./agents.ts"
import type { Capability, Phase, WindowEngine } from "./api.ts"
import { gatewayExecutable, type HostEnvironment } from "./gateway-env.ts"
import {
  bridgePresent,
  CLOCK_CLEAN,
  LEGACY_JUNIT,
  LEGACY_KINDS,
  type LegacyKind,
} from "./layout.ts"
import { systemProcesses, type ProcessPort } from "./process.ts"

export const evalRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..")
export const repoRoot = resolve(evalRoot, "../..")

export type GatewayBinary = { readonly path: string; readonly found: boolean }

export type Lookup = { readonly found: string } | { readonly error: string }

export type CapabilityEnv = {
  readonly repoRoot: string
  readonly platform: NodeJS.Platform
  gatewayBinary(): GatewayBinary
  exists(path: string): boolean
  readText(path: string): string | undefined
  listEntries(path: string): readonly string[]
  packageRoot(name: string): Lookup
  cargoMetadata(): Lookup
  browserExecutable(engine: WindowEngine): Lookup
  webWindow(): string
}

export type CapabilityEntry = {
  readonly phase: Phase
  readonly means: string
  absence(env: CapabilityEnv): string | undefined
}

export const MOCK_AGENTS_PACKAGE = "@nessalabs/mock-agents"

export const WORLD_BINARY_PACKAGE = "nessa-server"

function failure(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

function systemPackageRoot(name: string): Lookup {
  try {
    const require = createRequire(join(evalRoot, "package.json"))
    let directory = dirname(require.resolve(name))
    while (directory !== dirname(directory)) {
      const manifest = join(directory, "package.json")
      if (
        existsSync(manifest) &&
        (JSON.parse(readFileSync(manifest, "utf8")) as { name?: unknown }).name === name
      )
        return { found: directory }
      directory = dirname(directory)
    }
    return { error: `no package.json named ${name} above its entry` }
  } catch (error) {
    return { error: failure(error) }
  }
}

export const WEB_WINDOW_VARIABLE = "NESSA_EVAL_WEB"

export function webWindowDirectory(
  host: Readonly<Record<string, string | undefined>>,
  root: string,
): string {
  return host[WEB_WINDOW_VARIABLE] ?? join(root, "target/eval/web")
}

function systemBrowserExecutable(engine: WindowEngine): Lookup {
  try {
    const require = createRequire(join(evalRoot, "package.json"))
    const playwright = require("playwright") as Record<
      WindowEngine,
      { executablePath(): string }
    >
    const path = playwright[engine].executablePath()
    return existsSync(path)
      ? { found: path }
      : { error: `the Playwright ${engine} browser is not installed at ${path}` }
  } catch (error) {
    return { error: failure(error) }
  }
}

function once(read: () => Lookup): () => Lookup {
  let kept: Lookup | undefined
  return () => (kept ??= read())
}

export function cargoMetadataRun(
  processes: ProcessPort,
  root: string,
  host: HostEnvironment,
): Lookup {
  const env: Record<string, string> = {}
  for (const [name, value] of Object.entries(host))
    if (value !== undefined) env[name] = value
  const result = processes.run(
    "cargo",
    ["metadata", "--format-version", "1", "--manifest-path", join(root, "Cargo.toml")],
    env,
    `eval-capabilities-${process.pid}`,
  )
  if (result.status !== 0)
    return {
      error: `cargo metadata exited with ${result.status ?? "no status"}: ${result.stderr.trim()}`,
    }
  return { found: result.stdout }
}

export function systemCapabilityEnv(): CapabilityEnv {
  const processes = systemProcesses()
  return {
    repoRoot,
    platform: process.platform,
    gatewayBinary: () => {
      const path = gatewayExecutable(undefined, process.env, repoRoot)
      return { path, found: existsSync(path) }
    },
    exists: existsSync,
    readText: (path) => {
      try {
        return readFileSync(path, "utf8")
      } catch {
        return undefined
      }
    },
    listEntries: (path) => {
      try {
        return readdirSync(path)
      } catch {
        return []
      }
    },
    packageRoot: systemPackageRoot,
    cargoMetadata: once(() => cargoMetadataRun(processes, repoRoot, process.env)),
    browserExecutable: systemBrowserExecutable,
    webWindow: () => webWindowDirectory(process.env, repoRoot),
  }
}

function parsedJson(text: string | undefined): unknown {
  if (text === undefined) return undefined
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

export const MOCK_AGENTS_MANIFESTS = ["capabilities/eval.json", "capabilities/model.json"]

export type Listed = { readonly listed: readonly string[] } | { readonly error: string }

export function mockAgentsCapabilities(env: CapabilityEnv): Listed {
  const root = env.packageRoot(MOCK_AGENTS_PACKAGE)
  if ("error" in root) return root
  return {
    listed: MOCK_AGENTS_MANIFESTS.flatMap((file) =>
      listedCapabilities(env.readText(join(root.found, file))),
    ),
  }
}

function listedCapabilities(text: string | undefined): readonly string[] {
  const manifest = parsedJson(text)
  if (
    typeof manifest !== "object" ||
    manifest === null ||
    !Object.hasOwn(manifest, "capabilities")
  )
    return []
  const listed = (manifest as { capabilities: unknown }).capabilities
  return Array.isArray(listed)
    ? listed.filter((name): name is string => typeof name === "string")
    : []
}

export function cleanCrates(env: CapabilityEnv): readonly string[] {
  return env.listEntries(join(env.repoRoot, CLOCK_CLEAN))
}

export function simClockBuilt(env: CapabilityEnv): boolean {
  const manifest = env.readText(join(env.repoRoot, "crates/nessa-timer/Cargo.toml")) ?? ""
  const feature = /^sim-clock\s*=\s*\[([^\]]*)\]/m.exec(manifest)
  return feature !== null && feature[1].trim().length > 0
}

type MetadataPackage = { readonly id: string; readonly name: string }
type MetadataDependency = {
  readonly pkg: string
  readonly dep_kinds?: readonly { readonly kind: string | null }[]
}
type MetadataNode = { readonly id: string; readonly deps?: readonly MetadataDependency[] }
type Metadata = {
  readonly packages: readonly MetadataPackage[]
  readonly workspace_members: readonly string[]
  readonly resolve: { readonly nodes: readonly MetadataNode[] } | null
}

function isMetadata(value: unknown): value is Metadata {
  if (typeof value !== "object" || value === null) return false
  const shape = value as Record<string, unknown>
  return (
    Array.isArray(shape.packages) &&
    Array.isArray(shape.workspace_members) &&
    typeof shape.resolve === "object" &&
    shape.resolve !== null &&
    Array.isArray((shape.resolve as Record<string, unknown>).nodes)
  )
}

const linked = (dependency: MetadataDependency) =>
  (dependency.dep_kinds ?? [{ kind: null }]).some((entry) => entry.kind === null)

export function linkedWorkspaceCrates(
  metadataText: string,
  rootPackage: string = WORLD_BINARY_PACKAGE,
): Listed {
  const metadata = parsedJson(metadataText)
  if (!isMetadata(metadata)) return { error: "cargo metadata printed no package graph" }
  const members = new Set(metadata.workspace_members)
  const names = new Map(metadata.packages.map((entry) => [entry.id, entry.name]))
  const nodes = new Map(
    (metadata.resolve?.nodes ?? []).map((node) => [node.id, node.deps ?? []]),
  )
  const root = [...members].find((id) => names.get(id) === rootPackage)
  if (root === undefined) return { error: `${rootPackage} is not a workspace member` }
  const seen = new Set<string>([root])
  const queue = [root]
  while (queue.length > 0) {
    const id = queue.shift() as string
    for (const dependency of nodes.get(id) ?? [])
      if (
        linked(dependency) &&
        members.has(dependency.pkg) &&
        !seen.has(dependency.pkg)
      ) {
        seen.add(dependency.pkg)
        queue.push(dependency.pkg)
      }
  }
  return { listed: [...seen].map((id) => names.get(id) ?? id).sort() }
}

function clockWarps(env: CapabilityEnv): string | undefined {
  if (!simClockBuilt(env)) return "the sim-clock feature of nessa-timer is empty"
  const metadata = env.cargoMetadata()
  if ("error" in metadata) return metadata.error
  const closure = linkedWorkspaceCrates(metadata.found)
  if ("error" in closure) return closure.error
  const clean = new Set(cleanCrates(env))
  const unmarked = closure.listed.filter((name) => !clean.has(name))
  if (unmarked.length > 0)
    return `crates ${WORLD_BINARY_PACKAGE} links are not marked in ${CLOCK_CLEAN}: ${unmarked.join(", ")}`
  return undefined
}

export function agentAbsence(
  name: Capability,
  env: CapabilityEnv,
  handles: boolean = AGENT_HANDLES,
): string | undefined {
  if (!handles)
    return "the world has no agent handles yet (AGENT_HANDLES in src/agents.ts)"
  const provided = mockAgentsCapabilities(env)
  if ("error" in provided)
    return `${MOCK_AGENTS_PACKAGE} could not be found: ${provided.error}`
  if (!provided.listed.includes(name))
    return `the pinned ${MOCK_AGENTS_PACKAGE} does not list ${name} in ${MOCK_AGENTS_MANIFESTS.join(" or ")}`
  return undefined
}

export const WIRED_BY_WORLD: ReadonlySet<Capability> = new Set([
  "agent.mock",
  "agent.adversarial",
])

const fromMockAgents = (name: Capability) => (env: CapabilityEnv) =>
  agentAbsence(name, env) ??
  (WIRED_BY_WORLD.has(name)
    ? undefined
    : `the world does not wire ${name} for its agents yet`)

const NOT_SHIPPED = "not shipped yet"

const notShipped = () => NOT_SHIPPED

const SUPPORTED = ["linux", "darwin"]

const onSupportedPlatform = (env: CapabilityEnv) =>
  SUPPORTED.includes(env.platform)
    ? undefined
    : `the world runs on Linux and macOS, not ${env.platform}`

const localWorld = (env: CapabilityEnv) => {
  const platform = onSupportedPlatform(env)
  if (platform !== undefined) return platform
  const binary = env.gatewayBinary()
  return binary.found
    ? undefined
    : `no gateway binary at ${binary.path} (build it with cargo build -p nessa-server, or set MCP_LIVE_NESSA)`
}

export const windowAbsence = (engine: WindowEngine) => (env: CapabilityEnv) => {
  const world = localWorld(env)
  if (world !== undefined) return world
  const browser = env.browserExecutable(engine)
  if ("error" in browser) return browser.error
  const built = env.webWindow()
  return env.exists(built)
    ? undefined
    : `no web window at ${built} (build it with pnpm eval:web, or set ${WEB_WINDOW_VARIABLE})`
}

const legacyBridge = (env: CapabilityEnv) =>
  bridgePresent(env.repoRoot, env.exists, env.listEntries)
    ? undefined
    : "the legacy bridge folder is missing or empty"

const LEGACY_MEANS: Readonly<Record<LegacyKind, string>> = {
  stress: "the bridge to the stress runner",
  pair: "the bridge to the pair runner",
  chaos: "the bridge to the chaos runner",
  checks: "the bridge to the old check scripts",
}

const legacyEntries = Object.fromEntries(
  LEGACY_KINDS.map((kind) => [
    `legacy.${kind}`,
    { phase: "E0", means: LEGACY_MEANS[kind], absence: legacyBridge },
  ]),
) as Readonly<Record<`legacy.${LegacyKind}`, CapabilityEntry>>

export const registry: Readonly<Record<Capability, CapabilityEntry>> = {
  "world.local": {
    phase: "E0",
    means: "a local gateway owned by the world",
    absence: localWorld,
  },
  "world.window.chromium": {
    phase: "E4",
    means: "a desktop window in a Chromium page",
    absence: windowAbsence("chromium"),
  },
  "world.window.webkit": {
    phase: "E4",
    means: "a desktop window in a WebKit page",
    absence: windowAbsence("webkit"),
  },
  "world.pair": {
    phase: "E4",
    means: "two replicas on one Postgres",
    absence: notShipped,
  },
  "world.postgres": {
    phase: "E4",
    means: "a Postgres URL is given (CI service)",
    absence: notShipped,
  },
  "world.hosted": { phase: "E4", means: "the hosted gateway", absence: notShipped },
  "world.cells": { phase: "E4", means: "cells", absence: notShipped },
  "world.sandbox.root": {
    phase: "E4",
    means: "root sandboxes with network namespaces",
    absence: notShipped,
  },
  "people.many": {
    phase: "E4",
    means: "several people signed in at once",
    absence: localWorld,
  },
  "people.window": {
    phase: "E4",
    means: "a window signed in as a person who is not the owner",
    absence: notShipped,
  },
  "records.read": {
    phase: "E0",
    means: "typed record readers",
    absence: localWorld,
  },
  "agent.mock": {
    phase: "E2a",
    means: "mock-agents over ACP, launched by the world's gateway",
    absence: (env) => localWorld(env) ?? fromMockAgents("agent.mock")(env),
  },
  "agent.mock.native": {
    phase: "E4",
    means: "mock-agents under the real adapters, launched by the world's gateway",
    absence: notShipped,
  },
  "agent.mock.claude": {
    phase: "E2a",
    means:
      "mock-claude runs as the gateway's claude runtime (it selects the model the session asks for)",
    absence: notShipped,
  },
  "agent.mock.opencode": {
    phase: "E4",
    means: "mock-opencode runs as the gateway's opencode runtime",
    absence: notShipped,
  },
  "agent.mock.kiro": {
    phase: "E4",
    means: "mock-kiro runs as the gateway's kiro runtime",
    absence: notShipped,
  },
  "agent.hold": {
    phase: "E2a",
    means: "a mock agent holds a tool call until the check releases it",
    absence: notShipped,
  },
  "agent.modelClient": {
    phase: "E2b",
    means: "the mock calls a model with the launch's credential",
    absence: fromMockAgents("agent.modelClient"),
  },
  "agent.apiKeyTurn": {
    phase: "E2b",
    means: "team turns through the egress with an API key",
    absence: fromMockAgents("agent.apiKeyTurn"),
  },
  "agent.adversarial": {
    phase: "E2b",
    means: "the mock acts as an attacker on request",
    absence: fromMockAgents("agent.adversarial"),
  },
  "agent.realCli": {
    phase: "E4",
    means: "the real pinned CLIs (nightly)",
    absence: notShipped,
  },
  "provider.fake": {
    phase: "E2a",
    means: "the fake model provider",
    absence: fromMockAgents("provider.fake"),
  },
  "clock.real": { phase: "E0", means: "the real clock", absence: () => undefined },
  "clock.warp.monotonic": {
    phase: "E3",
    means: "warps of now() and every sleep",
    absence: clockWarps,
  },
  "clock.warp.wall": {
    phase: "E3",
    means: "warps of the wall clock (no egress, no sandboxes)",
    absence: clockWarps,
  },
  "clock.jitter": {
    phase: "E3",
    means: "seeded stretch of each sleep",
    absence: notShipped,
  },
  "clock.window": {
    phase: "E3",
    means: "the window's clock follows the sim clock",
    absence: notShipped,
  },
  "fault.agent": {
    phase: "E4",
    means: "crash or hang one mock agent once",
    absence: notShipped,
  },
  "fault.kill": {
    phase: "E0",
    means: "kill and restart a process the world owns",
    absence: onSupportedPlatform,
  },
  "fault.proxy": {
    phase: "E3",
    means: "delay, stall or drop client connections",
    absence: notShipped,
  },
  "fault.slowStore": {
    phase: "E3",
    means: "seeded delay at store statements",
    absence: notShipped,
  },
  "fault.flags": { phase: "E3", means: "runtime guard mutations", absence: notShipped },
  "fault.partition": {
    phase: "E4",
    means: "cut a replica off Postgres",
    absence: notShipped,
  },
  "effects.canary": {
    phase: "E3",
    means: "canary MCP server and filesystem sentinel",
    absence: notShipped,
  },
  metrics: {
    phase: "E4",
    means: "memory, file descriptors, CPU, latency, frame time",
    absence: notShipped,
  },
  ...legacyEntries,
  "legacy.junit": {
    phase: "S1",
    means: "rule tags on stress results",
    absence: (env) =>
      env.exists(join(env.repoRoot, LEGACY_JUNIT))
        ? undefined
        : `${LEGACY_JUNIT} does not exist`,
  },
}

export const capabilityNames = Object.keys(registry) as readonly Capability[]

export function isCapability(name: string): name is Capability {
  return Object.hasOwn(registry, name)
}

export type Presence = (capability: Capability) => boolean

export type Absence = (capability: Capability) => string | undefined

export function absences(env: CapabilityEnv): Absence {
  const known = new Map<Capability, string | undefined>()
  return (capability) => {
    if (known.has(capability)) return known.get(capability)
    const why = registry[capability].absence(env)
    known.set(capability, why)
    return why
  }
}

export function presence(absence: Absence): Presence {
  return (capability) => absence(capability) === undefined
}

export function detect(env: CapabilityEnv): Presence {
  return presence(absences(env))
}

export function missing(
  needs: readonly Capability[],
  present: Presence,
): readonly Capability[] {
  return [...new Set(needs)].filter((need) => !present(need))
}

export function marksShipped(entry: CapabilityEntry): boolean {
  return entry.absence !== notShipped
}
