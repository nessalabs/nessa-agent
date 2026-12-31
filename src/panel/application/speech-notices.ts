import type { DictationNotice } from "../../dictation/model/dictation"

export class SpeechNotices {
  private told: DictationNotice | null = null
  private isKept = false
  private readonly listeners = new Set<() => void>()

  readonly current = () => this.told

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => void this.listeners.delete(listener)
  }

  readonly tell = (notice: DictationNotice) => {
    if (!this.isKept) this.put(notice)
  }

  readonly keep = (notice: DictationNotice) => this.put(notice, true)

  readonly spokeAgain = () => {
    if (this.told && !this.isKept) this.put(null)
  }

  readonly dismiss = () => this.put(null)

  private put(notice: DictationNotice | null, isKept = false) {
    this.isKept = isKept
    this.told = notice
    for (const listener of [...this.listeners]) listener()
  }
}
