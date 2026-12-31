import { prepareSubmission } from "@nessa/client/internal"

import { isNotAdmitted, type ConversationEffects } from "../../conversation"
import type { AskedPlace } from "./asked-place"

export function offersScreen(
  effects: ConversationEffects,
  place: () => Pick<AskedPlace, "open" | "over"> | null,
): ConversationEffects {
  return {
    ...effects,
    async submit(prepared) {
      const screens = place()
      if (!screens || prepared.mode !== "queued" || prepared.screen)
        return effects.submit(prepared)
      const { turnId, sessionId } = prepared
      const screen = await screens.open(turnId, sessionId).catch((error: unknown) => {
        console.warn("Panel: this message can't use the screen", error)
        return null
      })
      if (!screen) return effects.submit(prepared)
      try {
        return await effects.submit(prepareSubmission({ ...prepared, screen }))
      } catch (error) {
        if (isNotAdmitted(error)) await screens.over(turnId)
        throw error
      }
    },
  }
}
