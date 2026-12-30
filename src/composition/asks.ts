import { askNotSent, askPanelOpen, askPicture, askTaken, nextAsk, onAsked } from "../host"
import { askChat } from "../panel/adapters/ask-chat"
import { sendAsks, type AskSource } from "../panel/application/send-asks"
import type { AppStore } from "../store"
import type { AppDependencies } from "./dependencies"

const source: AskSource = {
  next: nextAsk,
  picture: async (id) => {
    try {
      const bytes = await askPicture(id)
      return new File([bytes], "Screenshot.jpg", { type: "image/jpeg" })
    } catch (error) {
      console.warn("Ask: sent without a picture of the screen", error)
      return null
    }
  },
  taken: askTaken,
  notSent: askNotSent,
}

export function startAsks(
  store: AppStore,
  { attachments, digest }: Pick<AppDependencies, "attachments" | "digest">,
): void {
  const asked = sendAsks(
    source,
    askChat({
      store,
      resources: attachments,
      digest,
      isPanelOpen: () =>
        askPanelOpen().catch((error: unknown) => {
          console.warn("Ask: whether the panel is open could not be read", error)
          return true
        }),
      storage: window.localStorage,
      timers: {
        setTimeout: (run, ms) => window.setTimeout(run, ms),
        clearTimeout: (handle) => window.clearTimeout(handle as number),
      },
    }),
  )
  void onAsked(asked)
    .then(asked)
    .catch((error: unknown) => console.warn("Ask: Nessa Panel does not hear asks", error))
}
