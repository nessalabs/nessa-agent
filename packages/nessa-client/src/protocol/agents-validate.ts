import {
  AgentAccountKind,
  AgentLaunchSource,
  AgentRuntimeNoteKind,
  AgentRuntimeState,
  AgentStartedSource,
  NativeHooksAgent,
  bounds,
} from "../generated/product.js"
import type {
  AgentRuntimeStatus,
  AgentsDescribeResult,
  AgentsListResult,
  AgentsApplyLaunchSourcesResult,
  AgentsSetLaunchSourceResult,
  AgentsRecheckRuntimesResult,
  AgentsRuntimeStatusResult,
  AgentsSetEnabledResult,
  AgentsSetExecutablePathResult,
  AgentsSetNativeHooksResult,
  ApprovalModeChoice,
} from "../generated/product.js"
import { wellFormedText } from "./unicode.js"

const utf8 = new TextEncoder()
const modes = new Set(["ask", "auto", "full"])

function object(value: unknown): Record<string, unknown> {
  if (value === null || typeof value !== "object" || Array.isArray(value))
    throw new Error("Invalid agent catalog response")
  return value as Record<string, unknown>
}

function text(value: Record<string, unknown>, key: string, max: number): string {
  const field = value[key]
  if (typeof field !== "string" || !field || utf8.encode(field).byteLength > max)
    throw new Error(`Invalid agent catalog ${key}`)
  return field
}

/** Validate the same model-specific choices on a catalog row or conversation view. */
export function approvalModeChoices(value: unknown): ApprovalModeChoice[] {
  if (!Array.isArray(value) || !value.length || value.length > 3)
    throw new Error("Invalid agent approval modes")
  const seen = new Set<string>()
  for (const entry of value) {
    const item = object(entry)
    const id = text(item, "id", 4)
    if (!modes.has(id) || seen.has(id)) throw new Error("Invalid agent approval mode")
    seen.add(id)
    text(item, "name", 64)
    text(item, "description", 512)
  }
  if (!seen.has("ask")) throw new Error("Agent has no default approval mode")
  return value as ApprovalModeChoice[]
}

function hooksChoice(value: unknown): "off" | "on" {
  if (value !== "off" && value !== "on") throw new Error("Invalid native hooks choice")
  return value
}

/** Validate one authenticated gateway catalog before it reaches a picker. */
export function agentsList(value: unknown): AgentsListResult {
  const result = object(value)
  const hooks = object(result.nativeHooks)
  for (const agent of Object.values(NativeHooksAgent)) hooksChoice(hooks[agent])
  if (!Array.isArray(result.agents) || result.agents.length > bounds.maxConfiguredAgents)
    throw new Error("Invalid configured agents")
  const agents = new Set<string>()
  for (const entry of result.agents) {
    const agent = object(entry)
    const name = text(agent, "agent", 32)
    if (agents.has(name)) throw new Error("Repeated configured agent")
    agents.add(name)
    const defaultModel = text(agent, "defaultModel", 256)
    if (!Array.isArray(agent.models) || !agent.models.length || agent.models.length > 256)
      throw new Error("Invalid agent models")
    const models = new Set<string>()
    for (const entry of agent.models) {
      const model = object(entry)
      const id = text(model, "modelId", 256)
      if (models.has(id)) throw new Error("Repeated agent model")
      models.add(id)
      text(model, "displayName", 256)
      if (
        !Number.isSafeInteger(model.maxContextWindowTokens) ||
        (model.maxContextWindowTokens as number) < 1 ||
        (model.maxContextWindowTokens as number) > 4294967295 ||
        typeof model.reasoning !== "boolean" ||
        typeof model.imageInput !== "boolean"
      )
        throw new Error("Invalid agent model capabilities")
      approvalModeChoices(model.approvalModes)
    }
    if (!models.has(defaultModel)) throw new Error("Agent default model is unavailable")
    if (!startedSources.has(agent.launchSource as string))
      throw new Error("Invalid agent launch source")
  }
  if (!agents.has(text(result, "defaultAgent", 32)))
    throw new Error("Default agent is not configured")
  launchSourceChoices(result.launchSources)
  runtimeStatuses(result.runtimes)
  return result as unknown as AgentsListResult
}

const startedSources = new Set<string>(Object.values(AgentStartedSource))
const launchSources = new Set<string>(Object.values(AgentLaunchSource))

/** The stored launch source of every agent: one entry each, at most one per
 * agent this build knows. */
function launchSourceChoices(value: unknown): void {
  if (!Array.isArray(value) || value.length > bounds.maxConfiguredAgents)
    throw new Error("Invalid launch sources")
  const seen = new Set<string>()
  for (const entry of value) {
    const choice = object(entry)
    const agent = text(choice, "agent", 32)
    if (seen.has(agent) || !launchSources.has(choice.source as string))
      throw new Error("Invalid launch source")
    seen.add(agent)
  }
}

/** Validate a launch source answer. */
export function agentsApplyLaunchSources(value: unknown): AgentsApplyLaunchSourcesResult {
  const result = object(value)
  if (typeof result.restarting !== "boolean")
    throw new Error("Invalid launch sources restart result")
  return value as AgentsApplyLaunchSourcesResult
}

export function agentsSetLaunchSource(value: unknown): AgentsSetLaunchSourceResult {
  const result = object(value)
  if (typeof result.applied !== "boolean") throw new Error("Invalid launch source result")
  return value as AgentsSetLaunchSourceResult
}

/** Validate the schema-owned bound before sending a launch source command. */
export function launchSourceRequestId(value: string): string {
  if (
    typeof value !== "string" ||
    !wellFormedText(value) ||
    Array.from(value).length < bounds.minLaunchSourceRequestIdCharacters ||
    utf8.encode(value).byteLength > bounds.maxLaunchSourceRequestIdBytes
  )
    throw new Error("Invalid launch source request ID")
  return value
}

const hookAgents = new Set<string>(Object.values(NativeHooksAgent))

/** Validate a hooks result, and that it answers the command that was sent:
 * the same request ID and harness. */
export function agentsSetNativeHooks(
  value: unknown,
  sent: { readonly agent: string; readonly requestId: string },
): AgentsSetNativeHooksResult {
  const result = object(value)
  const agent = text(result, "agent", 32)
  if (!hookAgents.has(agent)) throw new Error("Invalid native hooks agent")
  const requestId = nativeHooksRequestId(
    text(result, "requestId", bounds.maxNativeHooksRequestIdBytes),
  )
  if (typeof result.enabled !== "boolean") throw new Error("Invalid native hooks choice")
  if (requestId !== sent.requestId || agent !== sent.agent)
    throw new Error("Native hooks result answers a different command")
  return value as AgentsSetNativeHooksResult
}

/** Validate the schema-owned invocation bound before sending a hooks command. */
export function nativeHooksRequestId(value: string): string {
  if (
    typeof value !== "string" ||
    !wellFormedText(value) ||
    Array.from(value).length < bounds.minNativeHooksRequestIdCharacters ||
    utf8.encode(value).byteLength > bounds.maxNativeHooksRequestIdBytes
  )
    throw new Error("Invalid native hooks request ID")
  return value
}

const accountKinds = new Set<string>(Object.values(AgentAccountKind))

/** Validate the agents this gateway's build knows before any surface reads
 * their facts. */
export function agentsDescribe(value: unknown): AgentsDescribeResult {
  const result = object(value)
  if (!Array.isArray(result.agents) || !result.agents.length)
    throw new Error("Invalid agent descriptions")
  const names = new Set<string>()
  for (const entry of result.agents) {
    const agent = object(entry)
    const name = text(agent, "name", 32)
    if (names.has(name)) throw new Error("Repeated agent description")
    names.add(name)
    text(agent, "displayName", 64)
    text(agent, "terminalSignIn", 256)
    text(agent, "catalogProvider", 64)
    text(agent, "mark", 64)
    text(agent, "signInArt", 64)
    for (const [key, max] of [
      ["figure", 64],
      ["keyHint", 512],
      ["bundledEntry", 512],
      ["bundledModel", 256],
      ["folderVariable", 128],
    ] as const)
      if (agent[key] !== undefined) text(agent, key, max)
    if (
      !Array.isArray(agent.terminalApps) ||
      agent.terminalApps.some((app) => typeof app !== "string" || !app)
    )
      throw new Error("Invalid agent terminal apps")
    if (
      !Array.isArray(agent.accountKinds) ||
      !agent.accountKinds.length ||
      agent.accountKinds.some((kind) => !accountKinds.has(kind as string)) ||
      (agent.credential !== "native" && agent.credential !== "kept") ||
      [
        "needsSignIn",
        "nativeHooks",
        "hasMock",
        "ownSignIn",
        "usageLimits",
        "offeredAtSetup",
        "asksBeforeEveryTool",
        "enabled",
      ].some((fact) => typeof agent[fact] !== "boolean")
    )
      throw new Error("Invalid agent description")
    if ((agent.launch !== undefined) !== (agent.kind === "standard-acp"))
      throw new Error("Invalid agent launch")
    if (agent.launch !== undefined) launch(agent.launch)
  }
  return value as AgentsDescribeResult
}

function launch(value: unknown): void {
  const described = object(value)
  if (
    typeof described.program !== "string" ||
    !described.program ||
    !Array.isArray(described.arguments) ||
    described.arguments.some((argument) => typeof argument !== "string") ||
    typeof described.launchDigest !== "string" ||
    !/^[0-9a-f]{64}$/.test(described.launchDigest)
  )
    throw new Error("Invalid agent launch")
}

function runtimeStatus(value: unknown): AgentRuntimeStatus {
  const status = object(value) as unknown as AgentRuntimeStatus
  if (
    (status.invalidReason !== undefined) !==
    (status.state === AgentRuntimeState.Invalid)
  )
    throw new Error("Invalid runtime status")
  if ((status.newerPath !== undefined) !== (status.state === AgentRuntimeState.Shadowed))
    throw new Error("Invalid runtime status")
  if (status.notes !== undefined) runtimeNotes(status.notes)
  return status
}

const noteKinds = new Set<unknown>(Object.values(AgentRuntimeNoteKind))

function runtimeNotes(value: unknown): void {
  if (!Array.isArray(value) || value.length > bounds.maxRuntimeNotes)
    throw new Error("Invalid runtime notes")
  for (const entry of value) {
    const note = object(entry)
    if (!noteKinds.has(note.kind)) throw new Error("Invalid runtime note")
    const names = note.names
    if (
      !Array.isArray(names) ||
      names.length === 0 ||
      names.length > bounds.maxRuntimeNoteNames ||
      !names.every(
        (name) =>
          typeof name === "string" &&
          name !== "" &&
          utf8.encode(name).byteLength <= bounds.maxRuntimeNoteNameBytes,
      )
    )
      throw new Error("Invalid runtime note")
  }
}

function runtimeStatuses(value: unknown): void {
  if (!Array.isArray(value)) throw new Error("Invalid runtime statuses")
  const seen = new Set<string>()
  for (const entry of value) {
    const agent = runtimeStatus(entry).agent
    if (seen.has(agent)) throw new Error("Repeated runtime status")
    seen.add(agent)
  }
}

export function agentsRuntimeStatus(value: unknown): AgentsRuntimeStatusResult {
  const result = object(value)
  runtimeStatuses(result.agents)
  return result as unknown as AgentsRuntimeStatusResult
}

export function agentsRecheckRuntimes(value: unknown): AgentsRecheckRuntimesResult {
  const result = object(value) as unknown as AgentsRecheckRuntimesResult
  const agents = new Set(result.generations.map((each) => each.agent))
  if (agents.size !== result.generations.length)
    throw new Error("Repeated runtime generation")
  return result
}

export function agentsSetExecutablePath(
  value: unknown,
  sent: { readonly agent: string },
): AgentsSetExecutablePathResult {
  const result = object(value)
  if (runtimeStatus(result.status).agent !== sent.agent)
    throw new Error("Executable path result answers a different agent")
  return result as unknown as AgentsSetExecutablePathResult
}

export function agentsSetEnabled(
  value: unknown,
  sent: { readonly agent: string },
): AgentsSetEnabledResult {
  const result = object(value)
  if (result.agent !== sent.agent)
    throw new Error("Enablement result answers a different agent")
  if (
    typeof result.enabled !== "boolean" ||
    !Number.isSafeInteger(result.snapshotId) ||
    typeof result.gatewayEpoch !== "string"
  )
    throw new Error("Invalid enablement result")
  return result as unknown as AgentsSetEnabledResult
}

export function runtimeRequestId(value: string): string {
  if (
    typeof value !== "string" ||
    !wellFormedText(value) ||
    !value.length ||
    utf8.encode(value).byteLength > bounds.maxRuntimeRequestIdBytes
  )
    throw new Error("Invalid runtime request ID")
  return value
}

export function executablePath(value: string | null): string | null {
  if (value === null) return null
  if (
    typeof value !== "string" ||
    !wellFormedText(value) ||
    !value.startsWith("/") ||
    value.includes("\0") ||
    utf8.encode(value).byteLength > bounds.maxExecutablePathBytes
  )
    throw new Error("Invalid executable path")
  return value
}
