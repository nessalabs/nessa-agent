import type { CaptureArbiter } from "../../../capture"
import { dictationMicrophone } from "../../../dictation/adapters/microphone"
import { hostSpeech } from "../../../dictation/adapters/host-speech"
import { DictationController } from "../../../dictation/application/dictation-controller"
import type {
  DictationDrafts,
  DictationTimers,
  Hearing,
} from "../../../dictation/application/ports"
import type { DictationNotice } from "../../../dictation/model/dictation"

export function createDesktopDictation({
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
