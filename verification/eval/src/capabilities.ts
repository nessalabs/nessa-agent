import { existsSync, readdirSync, readFileSync } from "node:fs"
import { createRequire } from "node:module"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { AGENT_HANDLES, REAL_CLI_BINARIES } from "./agents.ts"
import type { Build, Capability, Phase, WindowEngine } from "./api.ts"
import {
  AUTHORITY_BUILD,
  authorityExecutable,
  EVAL_BUILD_COMMAND,
  fakeKmsExecutable,
  gatewayExecutable,
  type HostEnvironment,
  postgresUrl,
} from "./gateway-env.ts"
import {
  bridgePresent,
  CLOCK_CLEAN,
  LEGACY_JUNIT,
  LEGACY_KINDS,
  type LegacyKind,
} from "./layout.ts"
import { NATIVE_BUILD_COMMAND, nativeAppDirectory, nativePackages } from "./native-app.ts"
import { systemProcesses, type ProcessPort } from "./process.ts"
import { sandboxRunnerExecutable } from "./sandbox.ts"

export const evalRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..")
export const repoRoot = resolve(evalRoot, "../..")

export type GatewayBinary = { readonly path: string; readonly found: boolean }

export type Lookup = { readonly found: string } | { readonly error: string }

export type CapabilityTool =
  | "openssl"
  | "psql"
  | "fake-kms"
  | "sandbox-runner"
  | "unshare"
  | "ip"
  | "nft"
  | "setpriv"
  | "enterprise-authority"
  | "WebKitWebDriver"
  | "dbus-daemon"
  | "dpkg-deb"

export type CapabilityEnv = {
  readonly repoRoot: string
  readonly platform: NodeJS.Platform
  gatewayBinary(build?: Build): GatewayBinary
  exists(path: string): boolean
  readText(path: string): string | undefined
  listEntries(path: string): readonly string[]
  packageRoot(name: string): Lookup
  cargoMetadata(): Lookup
  browserExecutable(engine: WindowEngine): Lookup
  webWindow(): string
  nativeApp(): string
  hasDisplay(): boolean
  postgresUrl(): string | undefined
  isRoot(): boolean
  realCliEnabled(): boolean
  tool(name: CapabilityTool): Lookup
}

export type EvalFeature =
  | "sim-clock"
  | "slow-store"
  | "flags"
  | "login-shell"
  | "key-store"
  | "model-choices"
  | "catalog-agents"

export type CapabilityEntry = {
  readonly phase: Phase
  readonly means: string
  readonly evalFeature?: EvalFeature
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
    gatewayBinary: (build = "stress") => {
      const path = gatewayExecutable(undefined, process.env, repoRoot, build)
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
    nativeApp: () => nativeAppDirectory(process.env, repoRoot),
    hasDisplay: () => Boolean(process.env.DISPLAY),
    postgresUrl: () => postgresUrl(process.env),
    isRoot: () => process.getuid?.() === 0,
    realCliEnabled: () => process.env.NESSA_EVAL_REAL_CLI === "1",
    tool: (name) => {
      if (name === "fake-kms") {
        const path = fakeKmsExecutable(process.env, repoRoot)
        return existsSync(path)
          ? { found: path }
          : {
              error: `no fake KMS at ${path} (cargo build -p nessa-kms-aws --features fake --bin nessa-fake-kms)`,
            }
      }
      if (name === "enterprise-authority") {
        const path = authorityExecutable(process.env, repoRoot)
        return existsSync(path)
          ? { found: path }
          : {
              error: `no enterprise authority at ${path} (${AUTHORITY_BUILD}, or set NESSA_ENTERPRISE_EVAL)`,
            }
      }
      if (name === "sandbox-runner") {
        const path = sandboxRunnerExecutable(undefined, process.env, repoRoot)
        return existsSync(path)
          ? { found: path }
          : {
              error: `no sandbox runner at ${path} (cargo build -p nessa-sandbox-runner, or set NESSA_SANDBOX_RUNNER)`,
            }
      }
      return commandOnPath(processes, process.env, name)
    },
  }
}

function commandOnPath(
  processes: ProcessPort,
  host: HostEnvironment,
  name: string,
): Lookup {
  const env: Record<string, string> = {}
  for (const [key, value] of Object.entries(host))
    if (value !== undefined) env[key] = value
  const result = processes.run(
    "sh",
    ["-c", 'command -v "$1"', "sh", name],
    env,
    `eval-tool-${process.pid}`,
  )
  if (result.status !== 0 || result.stdout.trim() === "")
    return { error: `${name} is not on PATH` }
  return { found: result.stdout.trim() }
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
  return (
    /^sim-clock\s*=/m.test(manifest) &&
    env.exists(join(env.repoRoot, "crates/nessa-timer/src/clock/sim.rs"))
  )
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

export type Warp = "monotonic" | "wall"

export const EVERY_WORLD = "every world"

export type BoundCrate = {
  readonly reads: string
  readonly breaks: readonly Warp[]
  readonly reachedBy: readonly Capability[] | typeof EVERY_WORLD
}

export const CLOCK_BOUND: Readonly<Record<string, BoundCrate>> = {
  "nessa-postgres": {
    reads: "Postgres clock_timestamp() for leases and audit",
    breaks: ["monotonic", "wall"],
    reachedBy: [
      "world.postgres",
      "world.pair",
      "world.hosted",
      "world.cells",
      "fault.partition",
    ],
  },
  "nessa-model-egress": {
    reads:
      "the egress ledger's time from its database (SQLite unixepoch, Postgres clock_timestamp)",
    breaks: ["wall"],
    reachedBy: EVERY_WORLD,
  },
  "nessa-sandbox": {
    reads: "certificates dated by the clock and checked by peers on the real wall clock",
    breaks: ["wall"],
    reachedBy: ["world.sandbox.root", "world.hosted", "world.cells"],
  },
}

const WARPS: Readonly<Partial<Record<Capability, Warp>>> = {
  "clock.warp.monotonic": "monotonic",
  "clock.warp.wall": "wall",
}

const boundEverywhere = (warp: Warp) =>
  Object.entries(CLOCK_BOUND)
    .filter(([, bound]) => bound.reachedBy === EVERY_WORLD && bound.breaks.includes(warp))
    .map(([crate, bound]) => `${crate} reads ${bound.reads} in every world`)

export type WarpClash = { readonly warps: readonly Capability[]; readonly reason: string }

export function warpClash(needs: readonly Capability[]): WarpClash | undefined {
  const asked = new Set(needs)
  const warps = [...asked].filter((need) => Object.hasOwn(WARPS, need))
  const reasons = Object.entries(CLOCK_BOUND).flatMap(([crate, bound]) => {
    if (bound.reachedBy === EVERY_WORLD) return []
    const broken = warps.filter((warp) => bound.breaks.includes(WARPS[warp] as Warp))
    const reaching = bound.reachedBy.filter((capability) => asked.has(capability))
    return broken.length > 0 && reaching.length > 0
      ? [
          `${crate} reads ${bound.reads}, which ${broken.join(" and ")} cannot move, and ${reaching.join(", ")} runs it`,
        ]
      : []
  })
  return reasons.length > 0 ? { warps, reason: reasons.join("; ") } : undefined
}

function clockWarps(env: CapabilityEnv, warp: Warp): string | undefined {
  const everywhere = boundEverywhere(warp)
  if (everywhere.length > 0)
    return `a ${warp} warp cannot move what ${everywhere.join("; ")}`
  if (!simClockBuilt(env))
    return "nessa-timer has no sim clock (the sim-clock feature and src/clock/sim.rs)"
  const metadata = env.cargoMetadata()
  if ("error" in metadata) return metadata.error
  const closure = linkedWorkspaceCrates(metadata.found)
  if ("error" in closure) return closure.error
  const clean = new Set(cleanCrates(env))
  const unmarked = closure.listed.filter(
    (name) => !clean.has(name) && !Object.hasOwn(CLOCK_BOUND, name),
  )
  if (unmarked.length > 0)
    return `crates ${WORLD_BINARY_PACKAGE} links are neither marked in ${CLOCK_CLEAN} nor bound in CLOCK_BOUND: ${unmarked.join(", ")}`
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
  "agent.mock.opencode",
  "agent.mock.kiro",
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

const evalWorld = (env: CapabilityEnv) => {
  const local = localWorld(env)
  if (local !== undefined) return local
  const binary = env.gatewayBinary("eval")
  return binary.found
    ? undefined
    : `no eval binary at ${binary.path} (build it with ${EVAL_BUILD_COMMAND}, or set NESSA_EVAL_BINARY)`
}

const warpingWorld = (warp: Warp) => (env: CapabilityEnv) =>
  clockWarps(env, warp) ?? evalWorld(env)

const jitteringWorld = (env: CapabilityEnv) =>
  simClockBuilt(env)
    ? evalWorld(env)
    : "nessa-timer has no sim clock (the sim-clock feature and src/clock/sim.rs)"

function deploymentWorld(env: CapabilityEnv): string | undefined {
  const local = localWorld(env)
  if (local !== undefined) return local
  if (env.postgresUrl() === undefined)
    return "no Postgres URL (set NESSA_EVAL_POSTGRES_URL or NESSA_STRESS_POSTGRES_URL)"
  const tools = deploymentTools(env)
  if (tools !== undefined) return tools
  const psql = env.tool("psql")
  return "error" in psql ? psql.error : undefined
}

export function deploymentPrepareSkip(env: CapabilityEnv): string | undefined {
  const local = localWorld(env)
  if (local !== undefined) return local
  return deploymentTools(env)
}

function deploymentTools(env: CapabilityEnv): string | undefined {
  const kms = env.tool("fake-kms")
  if ("error" in kms) return kms.error
  const openssl = env.tool("openssl")
  if ("error" in openssl) return openssl.error
  return undefined
}

const SANDBOX_ROOT_TOOLS: readonly CapabilityTool[] = [
  "sandbox-runner",
  "unshare",
  "ip",
  "nft",
  "setpriv",
]

function sandboxRootWorld(env: CapabilityEnv): string | undefined {
  const local = localWorld(env)
  if (local !== undefined) return local
  if (env.platform !== "linux")
    return `root sandboxes with network namespaces run on Linux, not ${env.platform}`
  if (!env.isRoot()) return "root sandboxes with network namespaces require root (uid 0)"
  for (const tool of SANDBOX_ROOT_TOOLS) {
    const found = env.tool(tool)
    if ("error" in found) return found.error
  }
  return undefined
}

function realCliAgents(env: CapabilityEnv): string | undefined {
  const local = localWorld(env)
  if (local !== undefined) return local
  if (!env.realCliEnabled())
    return "agent.realCli runs nightly only (set NESSA_EVAL_REAL_CLI=1)"
  for (const relative of Object.values(REAL_CLI_BINARIES)) {
    if (relative === undefined) continue
    const path = join(env.repoRoot, relative)
    if (!env.exists(path))
      return `pinned agent CLI missing at ${path} (install harnesses under crates/nessa-sdk/harnesses/)`
  }
  return undefined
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

const NATIVE_TOOLS: readonly CapabilityTool[] = [
  "WebKitWebDriver",
  "dbus-daemon",
  "dpkg-deb",
]

const nativeWindow = (env: CapabilityEnv) => {
  const world = localWorld(env)
  if (world !== undefined) return world
  if (env.platform !== "linux")
    return `WebKitGTK has a WebDriver on Linux only, not ${env.platform}`
  if (!env.hasDisplay()) return "no DISPLAY (run under xvfb-run)"
  for (const tool of NATIVE_TOOLS) {
    const found = env.tool(tool)
    if ("error" in found) return found.error
  }
  const absent = Object.values(nativePackages(env.nativeApp())).find(
    (path) => !env.exists(path),
  )
  return absent === undefined
    ? undefined
    : `no built app at ${absent} (build it with ${NATIVE_BUILD_COMMAND})`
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
  "world.window.host": {
    phase: "E4",
    means:
      "a desktop window under the faked desktop host (installed apps, pickers, zoom, setup)",
    absence: localWorld,
  },
  "world.window.native": {
    phase: "E4",
    means: "the packaged Linux app in its own WebKitGTK windows",
    absence: nativeWindow,
  },
  "world.pair": {
    phase: "E4",
    means: "two replicas on one Postgres",
    absence: deploymentWorld,
  },
  "world.postgres": {
    phase: "E4",
    means: "a Postgres URL is given (CI service)",
    absence: deploymentWorld,
  },
  "world.hosted": { phase: "E4", means: "the hosted gateway", absence: localWorld },
  "world.cells": { phase: "E4", means: "cells", absence: localWorld },
  "world.sandbox.root": {
    phase: "E4",
    means: "root sandboxes with network namespaces",
    absence: sandboxRootWorld,
  },
  "people.many": {
    phase: "E4",
    means: "several people signed in at once",
    absence: localWorld,
  },
  "people.window": {
    phase: "E4",
    means: "a window signed in as a person who is not the owner",
    absence: localWorld,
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
    absence: (env) => localWorld(env) ?? fromMockAgents("agent.mock")(env),
  },
  "agent.mock.opencode": {
    phase: "E4",
    means: "mock-opencode runs as the gateway's opencode runtime",
    absence: (env) => localWorld(env) ?? fromMockAgents("agent.mock.opencode")(env),
  },
  "agent.mock.kiro": {
    phase: "E4",
    means: "mock-kiro runs as the gateway's kiro runtime",
    absence: (env) => localWorld(env) ?? fromMockAgents("agent.mock.kiro")(env),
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
    absence: realCliAgents,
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
    evalFeature: "sim-clock",
    absence: warpingWorld("monotonic"),
  },
  "clock.warp.wall": {
    phase: "E3",
    means: "warps of the wall clock",
    evalFeature: "sim-clock",
    absence: warpingWorld("wall"),
  },
  "clock.jitter": {
    phase: "E3",
    means: "seeded stretch of each sleep",
    evalFeature: "sim-clock",
    absence: jitteringWorld,
  },
  "clock.window": {
    phase: "E3",
    means: "the window's clock follows the sim clock",
    evalFeature: "sim-clock",
    absence: warpingWorld("monotonic"),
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
    absence: localWorld,
  },
  "fault.slowStore": {
    phase: "E3",
    means: "seeded delay at store statements",
    evalFeature: "slow-store",
    absence: evalWorld,
  },
  "fault.flags": {
    phase: "E3",
    means: "runtime guard mutations",
    evalFeature: "flags",
    absence: evalWorld,
  },
  "fault.loginShell": {
    phase: "E3",
    means: "a stand-in login shell (control/login-shell) the gateway captures from",
    evalFeature: "login-shell",
    absence: evalWorld,
  },
  "fault.keyStore": {
    phase: "E3",
    means:
      "a stand-in key store (the control/key-store folder) for the key a short vault password needs",
    evalFeature: "key-store",
    absence: evalWorld,
  },
  "catalog.modelChoices": {
    phase: "E3",
    means: "model choices for agents that report none (NESSA_EVAL_MODEL_CHOICES)",
    evalFeature: "model-choices",
    absence: evalWorld,
  },
  "catalog.agents": {
    phase: "E3",
    means:
      "catalog agents and their stand-in programs from the control folder (catalog-agents.json, programs/)",
    evalFeature: "catalog-agents",
    absence: evalWorld,
  },
  "fault.partition": {
    phase: "E4",
    means: "cut a replica off Postgres",
    absence: deploymentWorld,
  },
  "effects.canary": {
    phase: "E3",
    means: "canary MCP server and filesystem sentinel",
    absence: onSupportedPlatform,
  },
  metrics: {
    phase: "E4",
    means: "memory, file descriptors, CPU, latency, frame time",
    absence: notShipped,
  },
  "artifact.versions": {
    phase: "artifacts-A",
    means:
      "artifact ids, versions, receipts, edit_artifact, replacement and artifact.revise",
    absence: localWorld,
  },
  "artifact.comments": {
    phase: "artifacts-B",
    means: "comment threads on artifacts, their store and its tombstones",
    absence: localWorld,
  },
  "artifact.agent": {
    phase: "artifacts-C",
    means: "Ask agent on send and steer, and the agent's artifact tools",
    absence: localWorld,
  },
  "artifact.window": {
    phase: "artifacts-D",
    means: "the desktop artifact view, drafts, merge and comments",
    absence: () => undefined,
  },
  "artifact.library": {
    phase: "library-3a",
    means:
      "the Library listing of every chat's artifacts, artifact.library and artifact.opened",
    absence: localWorld,
  },
  "enterprise.status": {
    phase: "enterprise-E2",
    means:
      "a gateway with native enrollment holds an enterprise of one and answers enterprise.status from its view (a gateway without it has no organization key yet and answers enterprise_not_configured)",
    absence: localWorld,
  },
  "enterprise.link": {
    phase: "enterprise-E2",
    means:
      "an organization gateway linked to a served enterprise authority: join, leave and the view it holds from that authority",
    absence: notShipped,
  },
  "enterprise.authority": {
    phase: "enterprise-E8",
    means:
      "a served enterprise authority (nessa enterprise serve) over mutual TLS, with two organizations of its own joined and its fault hooks",
    absence: (env) => {
      const local = localWorld(env)
      if (local !== undefined) return local
      const found = env.tool("enterprise-authority")
      return "error" in found ? found.error : undefined
    },
  },
  "enterprise.signer": {
    phase: "enterprise-E1",
    means: "views signed by the authority's key, and a rotation of that key mid-run",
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
