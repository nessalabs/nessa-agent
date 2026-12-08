import { existsSync, readdirSync, readFileSync } from "node:fs"
import { createRequire } from "node:module"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { gatewayExecutable } from "../../../scripts/mcp-test-server/local-gateway.mjs"
import { AGENT_HANDLES } from "./agents.ts"
import type { Capability, Phase } from "./api.ts"
import {
  bridgePresent,
  CLOCK_CLEAN,
  LEGACY_JUNIT,
  LEGACY_KINDS,
  type LegacyKind,
} from "./layout.ts"

export const evalRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..")
export const repoRoot = resolve(evalRoot, "../..")

export type CapabilityEnv = {
  readonly repoRoot: string
  readonly platform: NodeJS.Platform
  gatewayBinary(): string | undefined
  exists(path: string): boolean
  readText(path: string): string | undefined
  listDirectories(path: string): readonly string[]
  listEntries(path: string): readonly string[]
  packageRoot(name: string): string | undefined
}

export type CapabilityEntry = {
  readonly phase: Phase
  readonly means: string
  present(env: CapabilityEnv): boolean
}

export const MOCK_AGENTS_PACKAGE = "@nessalabs/mock-agents"

function systemPackageRoot(name: string): string | undefined {
  try {
    const require = createRequire(join(evalRoot, "package.json"))
    return dirname(require.resolve(`${name}/package.json`))
  } catch {
    return undefined
  }
}

export function gatewayBinaryPath(
  variables: Readonly<Record<string, string | undefined>>,
  exists: (path: string) => boolean,
): string | undefined {
  const candidate = gatewayExecutable(undefined, variables)
  return exists(candidate) ? candidate : undefined
}

export function systemCapabilityEnv(): CapabilityEnv {
  return {
    repoRoot,
    platform: process.platform,
    gatewayBinary: () => gatewayBinaryPath(process.env, existsSync),
    exists: existsSync,
    readText: (path) => {
      try {
        return readFileSync(path, "utf8")
      } catch {
        return undefined
      }
    },
    listDirectories: (path) => {
      try {
        return readdirSync(path, { withFileTypes: true })
          .filter((entry) => entry.isDirectory())
          .map((entry) => entry.name)
      } catch {
        return []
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

export function mockAgentsCapabilities(env: CapabilityEnv): readonly string[] {
  const root = env.packageRoot(MOCK_AGENTS_PACKAGE)
  if (root === undefined) return []
  return MOCK_AGENTS_MANIFESTS.flatMap((file) =>
    listedCapabilities(env.readText(join(root, file))),
  )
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

export function worldCrates(env: CapabilityEnv): readonly string[] {
  return env
    .listDirectories(join(env.repoRoot, "crates"))
    .filter((name) => env.exists(join(env.repoRoot, "crates", name, "Cargo.toml")))
}

export function simClockBuilt(env: CapabilityEnv): boolean {
  const manifest = env.readText(join(env.repoRoot, "crates/nessa-timer/Cargo.toml")) ?? ""
  const feature = /^sim-clock\s*=\s*\[([^\]]*)\]/m.exec(manifest)
  return feature !== null && feature[1].trim().length > 0
}

function clockWarps(env: CapabilityEnv): boolean {
  const clean = new Set(cleanCrates(env))
  const crates = worldCrates(env)
  return (
    simClockBuilt(env) && crates.length > 0 && crates.every((name) => clean.has(name))
  )
}

export function agentPresent(
  name: Capability,
  env: CapabilityEnv,
  handles: boolean = AGENT_HANDLES,
): boolean {
  return handles && mockAgentsCapabilities(env).includes(name)
}

const fromMockAgents = (name: Capability) => (env: CapabilityEnv) =>
  agentPresent(name, env)

const notShipped = () => false

const localWorld = (env: CapabilityEnv) =>
  env.gatewayBinary() !== undefined && ["linux", "darwin"].includes(env.platform)

const legacyBridge = (env: CapabilityEnv) =>
  bridgePresent(env.repoRoot, env.exists, env.listEntries)

const LEGACY_MEANS: Readonly<Record<LegacyKind, string>> = {
  stress: "the bridge to the stress runner",
  pair: "the bridge to the pair runner",
  chaos: "the bridge to the chaos runner",
  checks: "the bridge to the old check scripts",
}

const legacyEntries = Object.fromEntries(
  LEGACY_KINDS.map((kind) => [
    `legacy.${kind}`,
    { phase: "E0", means: LEGACY_MEANS[kind], present: legacyBridge },
  ]),
) as Readonly<Record<`legacy.${LegacyKind}`, CapabilityEntry>>

export const registry: Readonly<Record<Capability, CapabilityEntry>> = {
  "world.local": {
    phase: "E0",
    means: "a local gateway owned by the world",
    present: localWorld,
  },
  "world.window.chromium": {
    phase: "E4",
    means: "a desktop window in a Chromium page",
    present: notShipped,
  },
  "world.window.webkit": {
    phase: "E4",
    means: "a desktop window in a WebKit page",
    present: notShipped,
  },
  "world.pair": {
    phase: "E4",
    means: "two replicas on one Postgres",
    present: notShipped,
  },
  "world.postgres": {
    phase: "E4",
    means: "a Postgres URL is given (CI service)",
    present: notShipped,
  },
  "world.hosted": { phase: "E4", means: "the hosted gateway", present: notShipped },
  "world.cells": { phase: "E4", means: "cells", present: notShipped },
  "world.sandbox.root": {
    phase: "E4",
    means: "root sandboxes with network namespaces",
    present: notShipped,
  },
  "people.many": {
    phase: "E4",
    means: "several people signed in at once",
    present: notShipped,
  },
  "records.read": {
    phase: "E0",
    means: "typed record readers",
    present: localWorld,
  },
  "agent.mock": {
    phase: "E2a",
    means: "mock-agents over ACP",
    present: fromMockAgents("agent.mock"),
  },
  "agent.mock.native": {
    phase: "E2a",
    means: "mock-agents under the real adapters",
    present: fromMockAgents("agent.mock.native"),
  },
  "agent.modelClient": {
    phase: "E2b",
    means: "the mock calls a model with the launch's credential",
    present: fromMockAgents("agent.modelClient"),
  },
  "agent.apiKeyTurn": {
    phase: "E2b",
    means: "team turns through the egress with an API key",
    present: fromMockAgents("agent.apiKeyTurn"),
  },
  "agent.adversarial": {
    phase: "E2b",
    means: "the mock acts as an attacker on request",
    present: fromMockAgents("agent.adversarial"),
  },
  "agent.realCli": {
    phase: "E4",
    means: "the real pinned CLIs (nightly)",
    present: notShipped,
  },
  "provider.fake": {
    phase: "E2a",
    means: "the fake model provider",
    present: fromMockAgents("provider.fake"),
  },
  "clock.real": { phase: "E0", means: "the real clock", present: () => true },
  "clock.warp.monotonic": {
    phase: "E3",
    means: "warps of now() and every sleep",
    present: clockWarps,
  },
  "clock.warp.wall": {
    phase: "E3",
    means: "warps of the wall clock (no egress, no sandboxes)",
    present: clockWarps,
  },
  "clock.jitter": {
    phase: "E3",
    means: "seeded stretch of each sleep",
    present: notShipped,
  },
  "clock.window": {
    phase: "E3",
    means: "the window's clock follows the sim clock",
    present: notShipped,
  },
  "fault.kill": {
    phase: "E0",
    means: "kill and restart a process the world owns",
    present: (env) => ["linux", "darwin"].includes(env.platform),
  },
  "fault.proxy": {
    phase: "E3",
    means: "delay, stall or drop client connections",
    present: notShipped,
  },
  "fault.slowStore": {
    phase: "E3",
    means: "seeded delay at store statements",
    present: notShipped,
  },
  "fault.flags": { phase: "E3", means: "runtime guard mutations", present: notShipped },
  "fault.partition": {
    phase: "E4",
    means: "cut a replica off Postgres",
    present: notShipped,
  },
  "effects.canary": {
    phase: "E3",
    means: "canary MCP server and filesystem sentinel",
    present: notShipped,
  },
  metrics: {
    phase: "E4",
    means: "memory, file descriptors, CPU, latency, frame time",
    present: notShipped,
  },
  ...legacyEntries,
  "legacy.junit": {
    phase: "S1",
    means: "rule tags on stress results",
    present: (env) => env.exists(join(env.repoRoot, LEGACY_JUNIT)),
  },
}

export const capabilityNames = Object.keys(registry) as readonly Capability[]

export function isCapability(name: string): name is Capability {
  return Object.hasOwn(registry, name)
}

export type Presence = (capability: Capability) => boolean

export function detect(env: CapabilityEnv): Presence {
  const known = new Map<Capability, boolean>()
  return (capability) => {
    const cached = known.get(capability)
    if (cached !== undefined) return cached
    const present = registry[capability].present(env)
    known.set(capability, present)
    return present
  }
}

export function missing(
  needs: readonly Capability[],
  present: Presence,
): readonly Capability[] {
  return [...new Set(needs)].filter((need) => !present(need))
}

export function marksShipped(entry: CapabilityEntry): boolean {
  return entry.present !== notShipped
}
