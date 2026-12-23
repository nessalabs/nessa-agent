import type { Clock } from "../ports/clock.js"

export const systemClock: Clock = {
  after(ms, elapsed) {
    const timer = setTimeout(elapsed, ms)
    return () => clearTimeout(timer)
  },
}
