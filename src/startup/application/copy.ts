import { startupLine } from "../../host/startup-refusals"
import type { GatewayStartupStatus } from "./gateway-startup"

export const COULD_NOT_START = startupLine()

export const TRY_AGAIN_HINT = "Trying again usually fixes this."

export function startupSentence(status: GatewayStartupStatus): string | undefined {
  switch (status.state) {
    case "starting":
      switch (status.step) {
        case "replacing":
          return "Finishing the last update…"
        case "launching":
          return "Starting…"
        default:
          return "Getting ready…"
      }
    case "failed":
      return COULD_NOT_START
    case "unavailable":
      return "Nessa couldn’t check whether it started."
    default:
      return undefined
  }
}
