import type { Clock } from "../clock.js"

type Timer = { at: number; elapsed: () => void }

export class ManualClock implements Clock {
  private now = 0
  private readonly timers = new Set<Timer>()

  get waiting(): number {
    return this.timers.size
  }

  after(ms: number, elapsed: () => void): () => void {
    const timer = { at: this.now + (ms > 0 ? ms : 0), elapsed }
    this.timers.add(timer)
    return () => {
      this.timers.delete(timer)
    }
  }

  async advance(ms: number): Promise<void> {
    const until = this.now + ms
    for (let next = this.due(until); next; next = this.due(until)) {
      this.now = next.at
      this.timers.delete(next)
      next.elapsed()
      await Promise.resolve()
    }
    this.now = until
  }

  private due(until: number): Timer | undefined {
    let first: Timer | undefined
    for (const timer of this.timers)
      if (timer.at <= until && (!first || timer.at < first.at)) first = timer
    return first
  }
}
