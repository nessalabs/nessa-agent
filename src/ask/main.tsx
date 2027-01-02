import { StrictMode } from "react"

import "@fontsource-variable/geist"
import "../styles.css"

import { createCaptureArbiter } from "../capture"
import { recordedWindow } from "../diagnostics/recorded-window"
import { monotonicElapsed } from "../clock"
import { dictationMicrophone } from "../dictation/adapters/microphone"
import { hostSpeech } from "../dictation/adapters/host-speech"
import { DictationController } from "../dictation/application/dictation-controller"
import { askBarDone, askSaid, onAskHold, recordWindowFailure } from "../host"
import { holdOf } from "./adapters/host-hold"
import { AskBar } from "./application/ask-bar"
import { AskBarView } from "./ui/ask-bar-view"

const recorded = recordedWindow(recordWindowFailure)

const timers = {
  now: monotonicElapsed(),
  setTimeout: (run: () => void, ms: number) => window.setTimeout(run, ms),
  clearTimeout: (handle: unknown) => window.clearTimeout(handle as number),
}

const bar = new AskBar({
  host: { said: askSaid, barDone: askBarDone },
  speech: hostSpeech,
  timers,
  dictation: (drafts, tell) =>
    new DictationController({
      speech: hostSpeech,
      microphone: dictationMicrophone(createCaptureArbiter()),
      drafts,
      timers,
      newToken: () => crypto.randomUUID(),
      tell,
    }),
})

void onAskHold((told) => bar.hold(holdOf(told))).catch((error: unknown) =>
  console.warn("Ask: the held keys are not heard", error),
)

const lessMotion = window.matchMedia("(prefers-reduced-motion: reduce)")
const followMotion = () => {
  document.documentElement.dataset.motion = lessMotion.matches ? "reduced" : "full"
}
followMotion()
lessMotion.addEventListener("change", followMotion)

const container = document.getElementById("root")
if (!container) throw new Error("missing #root")

recorded.rootIn(container).render(
  <StrictMode>
    <AskBarView bar={bar} />
  </StrictMode>,
)
