import type { SetupHandoff } from "../../host"

export interface SetupRecovery {
  heading: string
  detail: string
  offer: SetupRecoveryOffer | null
}

export type SetupRecoveryOffer = "hand-over-again" | "save-again"

export function setupRecovery(handoff: SetupHandoff | undefined): SetupRecovery | null {
  if (handoff === undefined) return null
  switch (handoff.outcome) {
    case "handed-over":
    case "no-native-host":
      return null
    case "setup-close-failed":
      return {
        heading: "This window wouldn’t close",
        detail: "The panel is ready.",
        offer: null,
      }
    case "setup-not-recorded":
      return {
        heading: "Setup wasn’t saved",
        detail: "Nessa will ask again next time.",
        offer: "save-again",
      }
    case "panel-unavailable":
    default:
      return {
        heading: "Couldn’t open the panel",
        detail: "Try again, or use the menu bar.",
        offer: "hand-over-again",
      }
  }
}
