import { backoffMs } from "./backoff.js"
import type { Follow } from "./follow.js"

const PAUSES = { firstMs: 250, longestMs: 10_000 }

export const pauseMs = (follow: Follow<unknown, unknown>, chance: number): number =>
  backoffMs(PAUSES, Math.max(0, follow.tries - 1), chance)
