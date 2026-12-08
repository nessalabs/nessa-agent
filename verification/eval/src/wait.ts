import { realTimer, type Timer } from "./time.ts"

const LOOK_MS = 50

export async function waitFor<T>(
  read: () => Promise<T> | T,
  holds: (value: T) => boolean,
  abort: AbortSignal,
  what: string,
  timer: Timer = realTimer(),
): Promise<T> {
  for (;;) {
    const value = await read()
    if (holds(value)) return value
    if (abort.aborted)
      throw new Error(`stopped waiting for ${what}; last read ${JSON.stringify(value)}`)
    await timer.sleep(LOOK_MS, abort)
  }
}
