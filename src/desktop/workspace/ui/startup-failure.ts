import { startupCode } from "../../../host/startup-refusals"
import type { WorkspaceFailureReason } from "../model/failure"

export function startupFailureCode(reason: WorkspaceFailureReason | null): string | null {
  switch (reason) {
    case "not-started":
      return startupCode("not-provisioned")
    case "not-ready":
      return startupCode("not-ready")
    case "not-listening":
      return startupCode("not-listening")
    case "wrong-stage":
      return startupCode("wrong-stage")
    default:
      return null
  }
}
