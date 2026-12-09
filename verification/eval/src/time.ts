import { setTimeout as wait } from "node:timers/promises"

export type Timer = {
  now(): number
  sleep(ms: number, abort?: AbortSignal): Promise<void>
}

export function wallNow(): number {
  return Date.now()
}

export function realTimer(): Timer {
  return {
    now: () => performance.now(),
    sleep: async (ms, abort) => {
      try {
        await wait(ms, undefined, { signal: abort })
      } catch (error) {
        if (abort?.aborted) return
        throw error
      }
    },
  }
}
