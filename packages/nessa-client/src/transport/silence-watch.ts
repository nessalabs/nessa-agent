import {
  justHeard,
  silenceStepMs,
  stepSilence,
  type Silence,
} from "../domain/model/silence.js"
import type { Clock } from "../ports/clock.js"

export class SilenceWatch {
  private silence: Silence = justHeard
  private sentBytes = 0
  private deliveredBytes = 0
  private stopTimer: (() => void) | undefined

  constructor(
    private readonly clock: Clock,
    private readonly on: { readonly ask: () => void; readonly gone: () => void },
  ) {}

  start(): void {
    this.stop()
    this.silence = justHeard
    this.wait()
  }

  stop(): void {
    this.stopTimer?.()
    this.stopTimer = undefined
  }

  heard(): void {
    this.silence = justHeard
  }

  sent(bytes: number): number {
    this.sentBytes += bytes
    return this.sentBytes
  }

  delivered(throughBytes: number): void {
    this.deliveredBytes = Math.max(this.deliveredBytes, throughBytes)
  }

  private wait(): void {
    this.stopTimer = this.clock.after(silenceStepMs, () => {
      const told = stepSilence(this.silence, this.sentBytes - this.deliveredBytes)
      this.silence = told.silence
      if (told.quiet === "gone") {
        this.stop()
        this.on.gone()
        return
      }
      this.wait()
      if (told.quiet === "ask") this.on.ask()
    })
  }
}
