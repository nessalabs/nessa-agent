import { untilAborted } from "./story.ts"
import { realTimer, type Timer } from "./time.ts"

const LOOK_MS = 50
const SHOWN = 400

function shown(value: unknown): string {
  try {
    const text = JSON.stringify(value) ?? String(value)
    return text.length > SHOWN ? `${text.slice(0, SHOWN)}…` : text
  } catch {
    return String(value)
  }
}

export async function waitFor<T>(
  read: () => Promise<T> | T,
  holds: (value: T) => boolean,
  abort: AbortSignal,
  what: string,
  timer: Timer = realTimer(),
): Promise<T> {
  let last: { value: T } | undefined
  const stopped = () =>
    new Error(
      `stopped waiting for ${what}; last read ${last === undefined ? "nothing" : shown(last.value)}`,
    )
  for (;;) {
    const value = await untilAborted(Promise.resolve(read()), abort).catch(
      (error: unknown) => {
        throw abort.aborted ? stopped() : error
      },
    )
    if (holds(value)) return value
    last = { value }
    if (abort.aborted) throw stopped()
    await timer.sleep(LOOK_MS, abort)
    if (abort.aborted) throw stopped()
  }
}
