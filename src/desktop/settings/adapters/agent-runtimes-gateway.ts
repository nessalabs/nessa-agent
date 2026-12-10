import {
  NessaRpcError,
  type AgentRuntimeInvalidReason,
  type AgentRuntimeStatus,
  type AgentsApi,
} from "@nessa/client"

export interface AgentRuntimesClient {
  readonly agents: Pick<AgentsApi, "recheckRuntimes" | "setExecutablePath">
}

export type RuntimeCommandProblem =
  | { readonly kind: "rate-limited"; readonly retryAfterMs: number }
  | { readonly kind: "invalid"; readonly reason: AgentRuntimeInvalidReason }
  | { readonly kind: "managed" }
  | { readonly kind: "forbidden" }
  | { readonly kind: "not-saved" }
  | { readonly kind: "unanswered" }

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

export interface AgentRuntimesGateway {
  recheck(agent: string | undefined, requestId: string): Promise<RecheckAnswer>
  setPath(agent: string, path: string | null, requestId: string): Promise<PinAnswer>
}

const invalidReasons: ReadonlySet<string> = new Set<AgentRuntimeInvalidReason>([
  "pinned_missing",
  "not_regular_file",
  "not_executable",
  "unsafe_folder",
  "temporary_folder",
  "unsupported_shim",
  "version_unreadable",
  "path_unstorable",
])

function detail(details: unknown, key: string): unknown {
  return typeof details === "object" && details !== null && Object.hasOwn(details, key)
    ? (details as Record<string, unknown>)[key]
    : undefined
}

export function runtimeProblemOf(error: unknown): RuntimeCommandProblem {
  if (!(error instanceof NessaRpcError)) return { kind: "unanswered" }
  switch (error.code) {
    case "rate_limited": {
      const wait = detail(error.details, "retryAfterMs")
      return {
        kind: "rate-limited",
        retryAfterMs: typeof wait === "number" && wait > 0 ? wait : 10_000,
      }
    }
    case "agent_executable_invalid": {
      const reason = detail(error.details, "reason")
      return typeof reason === "string" && invalidReasons.has(reason)
        ? { kind: "invalid", reason: reason as AgentRuntimeInvalidReason }
        : { kind: "unanswered" }
    }
    case "agent_runtime_managed":
      return { kind: "managed" }
    case "forbidden":
      return { kind: "forbidden" }
    case "agent_runtime_storage_failed":
    case "agent_runtime_audit_failed":
      return { kind: "not-saved" }
    default:
      return { kind: "unanswered" }
  }
}

export function agentRuntimesGateway(options: {
  connected: () => Promise<AgentRuntimesClient>
}): AgentRuntimesGateway {
  return {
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
        return { ok: false, problem: runtimeProblemOf(error) }
      }
    },
    setPath: async (agent, path, requestId) => {
      try {
        const client = await options.connected()
        const answer = await client.agents.setExecutablePath(agent, path, requestId)
        return { ok: true, gatewayEpoch: answer.gatewayEpoch, status: answer.status }
      } catch (error) {
        return { ok: false, problem: runtimeProblemOf(error) }
      }
    },
  }
}
