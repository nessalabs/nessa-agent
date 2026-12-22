import {
  AgentRuntimeCommandErrorCode,
  AgentRuntimeInvalidReason,
  NessaRpcError,
  type AgentRuntimeStatus,
  type AgentsApi,
} from "@nessa/client"

import {
  agentsDescribedAt,
  type DescribingClient,
} from "../../../onboarding/adapters/agents"
import type { AgentChoice } from "../../../onboarding/model/onboarding"

export interface AgentRuntimesClient {
  readonly agents: DescribingClient["agents"] &
    Pick<AgentsApi, "recheckRuntimes" | "setExecutablePath" | "setEnabled">
}

export type RuntimeCommandProblem =
  | { readonly kind: "rate-limited"; readonly retryAfterMs: number }
  | { readonly kind: "invalid"; readonly reason: AgentRuntimeInvalidReason }
  | { readonly kind: "managed" }
  | { readonly kind: "forbidden" }
  | { readonly kind: "not-saved" }
  | { readonly kind: "busy" }
  | { readonly kind: "in-progress" }
  | { readonly kind: "not-a-path" }
  | { readonly kind: "no-agents" }
  | { readonly kind: "refused" }
  | { readonly kind: "unanswered" }
  | { readonly kind: "launch-changed" }

export type RecheckAnswer =
  | {
      readonly ok: true
      readonly gatewayEpoch: string
      readonly generations: readonly {
        readonly agent: string
        readonly generation: number
      }[]
    }
  | { readonly ok: false; readonly problem: RuntimeCommandProblem }

export type PinAnswer =
  | {
      readonly ok: true
      readonly gatewayEpoch: string
      readonly status: AgentRuntimeStatus
    }
  | { readonly ok: false; readonly problem: RuntimeCommandProblem }

export type EnableAnswer =
  | {
      readonly ok: true
      readonly enabled: boolean
      readonly gatewayEpoch: string
      readonly snapshotId: number
    }
  | { readonly ok: false; readonly problem: RuntimeCommandProblem }

export interface AgentRuntimesGateway {
  describe(): Promise<readonly AgentChoice[] | undefined>
  recheck(agent: string | undefined, requestId: string): Promise<RecheckAnswer>
  setPath(agent: string, path: string | null, requestId: string): Promise<PinAnswer>
  setEnabled(
    agent: string,
    launchDigest: string | undefined,
    requestId: string,
  ): Promise<EnableAnswer>
}

const invalidReasons: ReadonlySet<string> = new Set(
  Object.values(AgentRuntimeInvalidReason),
)

const commandCodes: ReadonlySet<string> = new Set(
  Object.values(AgentRuntimeCommandErrorCode),
)

type Refusal = AgentRuntimeCommandErrorCode | "forbidden" | "invalid_request"

function refusalOf(code: string): Refusal | undefined {
  return commandCodes.has(code) || code === "forbidden" || code === "invalid_request"
    ? (code as Refusal)
    : undefined
}

function detail(details: unknown, key: string): unknown {
  return typeof details === "object" && details !== null && Object.hasOwn(details, key)
    ? (details as Record<string, unknown>)[key]
    : undefined
}

type RuntimeCommand = "recheck" | "pin" | "enable"

function problemFor(
  command: RuntimeCommand,
  refusal: Refusal,
  details: unknown,
): RuntimeCommandProblem {
  switch (refusal) {
    case "rate_limited": {
      const wait = detail(details, "retryAfterMs")
      return typeof wait === "number" && wait > 0
        ? { kind: "rate-limited", retryAfterMs: wait }
        : { kind: "refused" }
    }
    case "agent_executable_invalid": {
      const reason = detail(details, "reason")
      return typeof reason === "string" && invalidReasons.has(reason)
        ? { kind: "invalid", reason: reason as AgentRuntimeInvalidReason }
        : { kind: "refused" }
    }
    case "agent_runtime_managed":
      return { kind: "managed" }
    case "forbidden":
      return { kind: "forbidden" }
    case "agent_runtime_storage_failed":
    case "agent_runtime_audit_failed":
      return { kind: "not-saved" }
    case "temporarily_unavailable":
    case "request_reused":
      return { kind: "busy" }
    case "invalid_request":
      return command === "pin" ? { kind: "not-a-path" } : { kind: "refused" }
    case "launch_changed":
      return { kind: "launch-changed" }
    case "not_a_catalog_agent":
      return { kind: "refused" }
    case "conversations_not_configured":
      return { kind: "no-agents" }
  }
}

export function runtimeProblemOf(
  command: RuntimeCommand,
  error: unknown,
): RuntimeCommandProblem {
  if (!(error instanceof NessaRpcError)) return { kind: "unanswered" }
  const refusal = refusalOf(error.code)
  return refusal ? problemFor(command, refusal, error.details) : { kind: "refused" }
}

export function agentRuntimesGateway(options: {
  connected: () => Promise<AgentRuntimesClient>
}): AgentRuntimesGateway {
  return {
    describe: () => agentsDescribedAt(options.connected),
    recheck: async (agent, requestId) => {
      try {
        const client = await options.connected()
        const answer = await client.agents.recheckRuntimes(requestId, agent)
        return {
          ok: true,
          gatewayEpoch: answer.gatewayEpoch,
          generations: answer.generations,
        }
      } catch (error) {
        return { ok: false, problem: runtimeProblemOf("recheck", error) }
      }
    },
    setPath: async (agent, path, requestId) => {
      try {
        const client = await options.connected()
        const answer = await client.agents.setExecutablePath(agent, path, requestId)
        return { ok: true, gatewayEpoch: answer.gatewayEpoch, status: answer.status }
      } catch (error) {
        return { ok: false, problem: runtimeProblemOf("pin", error) }
      }
    },
    setEnabled: async (agent, launchDigest, requestId) => {
      try {
        const client = await options.connected()
        const answer = await client.agents.setEnabled(
          agent,
          launchDigest === undefined
            ? { enabled: false }
            : { enabled: true, launchDigest },
          requestId,
        )
        return {
          ok: true,
          enabled: answer.enabled,
          gatewayEpoch: answer.gatewayEpoch,
          snapshotId: answer.snapshotId,
        }
      } catch (error) {
        return { ok: false, problem: runtimeProblemOf("enable", error) }
      }
    },
  }
}
