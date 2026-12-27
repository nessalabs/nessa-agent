export type WorkspaceFailureReason =
  | "unavailable"
  | "unknown-session"
  | "not-waiting"
  | "not-supported"
  | "agent-not-configured"
  | "agent-unavailable"
  | "signed-out"
  | "not-started"
  | "not-ready"
  | "still-starting"
  | "not-listening"
  | "wrong-stage"
  | "source-gone"
  | "source-changed"

export type StageMismatch = {
  readonly bundle: string
  readonly requested: string
}

export interface FailureDiagnostic {
  readonly message: string
  readonly code?: string
}
