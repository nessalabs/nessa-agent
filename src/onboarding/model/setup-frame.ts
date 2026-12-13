import type { AgentReadiness } from "./onboarding"

export type SetupFrame = "none" | "short" | "long"

export interface SetupFrameInput {
  readonly answered: boolean
  readonly readiness: AgentReadiness
  readonly recovery: boolean
  readonly auditFailure: boolean
  readonly loginFailed: boolean
}

export function setupFrame({
  answered,
  readiness,
  recovery,
  auditFailure,
  loginFailed,
}: SetupFrameInput): SetupFrame {
  if (!answered) return "none"
  if (auditFailure) return "long"
  if (readiness === "ready") return "none"
  if (readiness === "needs-authentication" || loginFailed) return "long"
  if (readiness === "not-installed" || readiness === "unverified" || recovery)
    return "short"
  return "none"
}
