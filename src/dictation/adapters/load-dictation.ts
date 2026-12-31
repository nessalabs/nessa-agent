import type { CaptureArbiter } from "../../capture"
import { dictationMicrophone } from "./microphone"
import { hostSpeech } from "./host-speech"
import { DictationController } from "../application/dictation-controller"
import type { DictationDrafts, DictationTimers, Hearing } from "../application/ports"
import type { DictationNotice } from "../model/dictation"

export function createDictation({
  capture,
  hearsSpeech,
  sampleHearing,
  drafts,
  timers,
  newToken,
  tell,
}: {
  capture: CaptureArbiter
  hearsSpeech: boolean
  sampleHearing?: Hearing
  drafts: DictationDrafts
  timers: DictationTimers
  newToken: () => string
  tell: (notice: DictationNotice) => void
}): DictationController {
  const hearing = hearsSpeech
    ? { speech: hostSpeech, microphone: dictationMicrophone(capture) }
    : sampleHearing
  if (!hearing) {
    throw new Error("Dictation was started without a speech engine")
  }
  return new DictationController({
    ...hearing,
    drafts,
    timers,
    newToken,
    tell,
  })
}
