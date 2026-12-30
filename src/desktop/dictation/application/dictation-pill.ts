import type { PillSource } from "../../voice"
import type { DictationController } from "../../../dictation/application/dictation-controller"

export interface DictationOnPill {
  readonly dictation: Pick<
    DictationController,
    "snapshot" | "subscribe" | "done" | "cancel"
  >
  readonly title: (sessionId: string) => string | null
  readonly onTitles: (listener: () => void) => () => void
  readonly showChat: (sessionId: string) => void
}

export function dictationOnPill({
  dictation,
  title,
  onTitles,
  showChat,
}: DictationOnPill): PillSource {
  return {
    view: () => {
      const { phase, sessionId } = dictation.snapshot()
      if (sessionId === null || (phase !== "listening" && phase !== "finishing"))
        return null
      return {
        picture: {
          phase: "dictating",
          title: title(sessionId)?.trim() || "New chat",
          microphoneOn: true,
          speakerOn: true,
        },
        chatShown: true,
      }
    },
    press: (press) => {
      const { sessionId } = dictation.snapshot()
      if (press === "done") dictation.done()
      else if (press === "cancel") dictation.cancel()
      else if (press === "open" && sessionId !== null) showChat(sessionId)
    },
    subscribe: (listener) => {
      const stops = [dictation.subscribe(listener), onTitles(listener)]
      return () => stops.forEach((stop) => stop())
    },
  }
}
