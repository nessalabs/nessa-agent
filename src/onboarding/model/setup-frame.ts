import type { AgentReadiness } from "./onboarding"

/** Which setup card shows: none, the short mark card, or the long card that
 * holds a sign-in button, a key form or a note. */
export type SetupFrame = "none" | "short" | "long"

export interface SetupFrameInput {
  /** False until this agent's first readiness answer. */
  readonly answered: boolean
  readonly readiness: AgentReadiness
  /** The card was opened by a refused message, not as a first-use hint. */
  readonly recovery: boolean
  /** A saved key's audit write failed; its warning must stay visible. */
  readonly auditFailure: boolean
  /** The agent's sign-in could not be opened. */
  readonly loginFailed: boolean
}

/** The one rule for which setup card shows (AGENTMISS-001). */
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
  if (readiness === "not-installed" || recovery) return "short"
  return "none"
}
