import { createCaptureArbiter } from "../capture"
import { onSpeechElsewhere } from "../host"
import { hostSpeech } from "../dictation/adapters/host-speech"
import { lazyDictation } from "../dictation/adapters/lazy-dictation"
import {
  draftsAndBoxes,
  noDrafts,
  SpokenBoxes,
} from "../dictation/application/spoken-boxes"
import type { WindowDictation } from "../dictation/ui/dictation-context"
import { SpeechNotices } from "../panel"

export function panelDictation(now: () => number): {
  dictation: WindowDictation
  notices: SpeechNotices
} {
  const boxes = new SpokenBoxes()
  const notices = new SpeechNotices()
  const capture = createCaptureArbiter(() =>
    notices.keep({
      title: "The microphone may still be on",
      body: "Quit Nessa to be sure it is off.",
    }),
  )
  const controller = lazyDictation({
    speech: hostSpeech,
    load: () =>
      import("../dictation/adapters/load-dictation").then((module) =>
        module.createDictation({
          capture,
          hearsSpeech: true,
          drafts: draftsAndBoxes(noDrafts, boxes),
          timers: {
            now,
            setTimeout: (run, ms) => window.setTimeout(run, ms),
            clearTimeout: (handle) => window.clearTimeout(handle as number),
          },
          newToken: () => crypto.randomUUID(),
          tell: notices.tell,
        }),
      ),
    tell: notices.tell,
  })
  controller.subscribe(() => {
    if (controller.snapshot().phase === "listening") notices.spokeAgain()
  })
  onSpeechElsewhere(() => controller.away()).catch((error: unknown) =>
    console.warn("Speech: other windows are not followed", error),
  )
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) {
      void hostSpeech
        .readModel()
        .catch((error: unknown) =>
          console.warn("Speech: its model could not be read", error),
        )
      return
    }
    controller.away()
  })
  return { dictation: { controller, boxes, titleOf: () => null }, notices }
}
