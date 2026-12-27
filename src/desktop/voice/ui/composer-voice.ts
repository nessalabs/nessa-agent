import { useMemo } from "react"
import type { ComposerVoice } from "../../ui/composer"
import { useVoiceController, useVoiceSnapshot, useVoiceStart } from "./voice-context"

export function useComposerVoice(sessionId: string): ComposerVoice | undefined {
  const controller = useVoiceController()
  const snapshot = useVoiceSnapshot()
  const start = useVoiceStart()
  const open =
    snapshot !== undefined &&
    snapshot.sessionId === sessionId &&
    snapshot.phase !== "idle" &&
    snapshot.phase !== "failed" &&
    snapshot.phase !== "dropped"
  return useMemo(
    () =>
      controller && start
        ? {
            active: open,
            start: () => start(sessionId),
          }
        : undefined,
    [controller, start, open, sessionId],
  )
}
