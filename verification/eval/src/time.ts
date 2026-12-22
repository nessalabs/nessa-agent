import { setTimeout as wait } from "node:timers/promises"

export type Timer = {
  now(): number
  wallNow?(): number
  sleep(ms: number, abort?: AbortSignal): Promise<void>
}

export function realTimer(): Required<Timer> {
  return {
    now: () => performance.now(),
    wallNow: () => Date.now(),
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
