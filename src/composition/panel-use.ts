import { wouldLoseWork, type MessageEdits } from "../conversation"
import type { AppStore } from "../store"

export function reportPanelUse(
  store: Pick<AppStore, "getState" | "subscribe">,
  edits: Pick<MessageEdits, "held" | "subscribe">,
  tell: (inUse: boolean) => Promise<void>,
): () => void {
  let told: boolean | undefined
  const report = () => {
    const inUse = wouldLoseWork(store.getState().conversation, edits.held())
    if (inUse === told) return
    told = inUse
    void tell(inUse).catch((error: unknown) =>
      console.warn("The app was not told whether the panel is in use", error),
    )
  }
  store.subscribe(report)
  edits.subscribe(report)
  report()
  return () => {
    told = undefined
    report()
  }
}
