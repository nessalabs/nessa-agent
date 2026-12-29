import {
  AgentRuntimeCommandErrorCode,
  AgentRuntimeInvalidReason,
  refusalCode,
  refusalDetails,
  type AgentRuntimeStatus,
  type ClientGroups,
} from "@nessa/client/internal"

export type AgentRuntimesCalls = Pick<ClientGroups, "agents">

export type RuntimeCommandProblem =
  | { readonly kind: "rate-limited"; readonly retryAfterMs: number }
  | { readonly kind: "invalid"; readonly reason: AgentRuntimeInvalidReason }
  | { readonly kind: "managed" }
  | { readonly kind: "not_allowed" }
  | { readonly kind: "not-saved" }
  | { readonly kind: "busy" }
  | { readonly kind: "not-updated" }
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
  recheck(agent: string | undefined, requestId: string): Promise<RecheckAnswer>
  update(agent: string | undefined, requestId: string): Promise<RecheckAnswer>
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

type Refusal =
  AgentRuntimeCommandErrorCode | "not_allowed" | "invalid_request" | "unavailable"

function refusalOf(code: string): Refusal | undefined {
  return commandCodes.has(code) ||
    ["not_allowed", "invalid_request", "unavailable"].includes(code)
    ? (code as Refusal)
    : undefined
}

function detail(details: unknown, key: string): unknown {
  return typeof details === "object" && details !== null && Object.hasOwn(details, key)
    ? (details as Record<string, unknown>)[key]
    : undefined
}

type RuntimeCommand = "recheck" | "update" | "pin" | "enable"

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
    case "not_allowed":
      return { kind: "not_allowed" }
    case "agent_runtime_storage_failed":
    case "agent_runtime_audit_failed":
      return { kind: command === "update" ? "not-updated" : "not-saved" }
    case "busy":
    case "unavailable":
    case "request_reused":
      return { kind: command === "update" ? "not-updated" : "busy" }
    case "invalid_request":
      return command === "pin" ? { kind: "not-a-path" } : { kind: "refused" }
    case "launch_changed":
      return { kind: "launch-changed" }
    case "not_a_catalog_agent":
    case "gateway_cannot_restart":
      return { kind: "refused" }
    case "not_supported":
      return { kind: "no-agents" }
  }
}

export function runtimeProblemOf(
  command: RuntimeCommand,
  error: unknown,
): RuntimeCommandProblem {
  const code = refusalCode(error)
  if (code === undefined) return { kind: "unanswered" }
  const refusal = refusalOf(code)
  return refusal
    ? problemFor(command, refusal, refusalDetails(error))
    : { kind: "refused" }
}

export function agentRuntimesGateway(options: {
  connected: () => Promise<AgentRuntimesCalls>
}): AgentRuntimesGateway {
  const startsGenerations =
    (command: "recheck" | "update") =>
    async (agent: string | undefined, requestId: string): Promise<RecheckAnswer> => {
      try {
        const { agents } = await options.connected()
        const params = agent === undefined ? {} : { agent }
        const { gatewayEpoch, generations } =
          command === "update"
            ? await agents.updateRuntimes(params, { requestId })
            : await agents.checkRuntimes(params, { requestId })
        return { ok: true, gatewayEpoch, generations }
      } catch (error) {
        return { ok: false, problem: runtimeProblemOf(command, error) }
      }
    }
  return {
    recheck: startsGenerations("recheck"),
    update: startsGenerations("update"),
    setPath: async (agent, path, requestId) => {
      try {
        const { agents } = await options.connected()
        const answer = await agents.setExecutablePath({ agent, path }, { requestId })
        return { ok: true, gatewayEpoch: answer.gatewayEpoch, status: answer.status }
      } catch (error) {
        return { ok: false, problem: runtimeProblemOf("pin", error) }
      }
    },
    setEnabled: async (agent, launchDigest, requestId) => {
      try {
        const { agents } = await options.connected()
        const answer = await agents.setEnabled(
          {
            agent,
            ...(launchDigest === undefined
              ? { enabled: false }
              : { enabled: true, ifLaunchDigest: launchDigest }),
          },
          { requestId },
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
