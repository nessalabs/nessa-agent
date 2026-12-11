import type { WorkspaceFailureReason } from "../workspace/model/failure"
import { startupFailureCode } from "../workspace/ui/startup-failure"

const every = {
  unavailable: true,
  "unknown-session": true,
  "not-waiting": true,
  "not-supported": true,
  "agent-not-configured": true,
  "agent-unavailable": true,
  "signed-out": true,
  "not-started": true,
  "not-ready": true,
  "still-starting": true,
  "not-listening": true,
  "wrong-stage": true,
  "source-gone": true,
  "source-changed": true,
} satisfies Record<WorkspaceFailureReason, true>

export const failureReasons = Object.keys(every) as WorkspaceFailureReason[]

export const startupScreenReasons = failureReasons.filter(
  (reason) => startupFailureCode(reason) !== null,
)

export const indexRefusedReasons = failureReasons.filter(
  (reason) => startupFailureCode(reason) === null,
)
