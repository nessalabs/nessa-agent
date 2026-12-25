import type { NessaPage } from "@nessa/client"

type Follow = NessaPage["client"]["workflows"]["followList"]
export type FollowOptions = Pick<NonNullable<Parameters<Follow>[0]>, "signal" | "onState">

export interface Clock {
  readonly after: (ms: number, run: () => void) => () => void
}

export interface FollowParts {
  readonly nessa: Pick<NessaPage, "refusal">
  readonly clock: Clock
}

interface Heard<Told> {
  readonly told: (now: Told, isLeft: () => boolean) => unknown
  readonly waits?: (code: string | undefined) => void
  readonly ended: (cause: unknown) => void
}

interface Turn<Told> {
  readonly changes: readonly Told[]
  readonly more?: boolean
}

const TRY_AGAIN_AFTER_MS = 1_000
const LONGEST_PAUSE_MS = 8_000

export const openFollows =
  ({ nessa, clock }: FollowParts) =>
  <Told>(
    follow: (options: FollowOptions) => AsyncIterable<Turn<Told>>,
    { told, waits, ended }: Heard<Told>,
  ): (() => void) => {
    const leaving = new AbortController()
    const { signal } = leaving
    const isLeft = () => signal.aborted
    const onState: FollowOptions["onState"] = (state, code) => {
      if (state === "waiting" && !isLeft()) waits?.(code)
    }
    const pause = (ms: number) =>
      new Promise<void>((resolve) => {
        const endWait = clock.after(ms, resolve)
        const leave = () => {
          endWait()
          resolve()
        }
        signal.addEventListener("abort", leave, { once: true })
      })
    const tell = async (now: Told) => {
      for (
        let ms = TRY_AGAIN_AFTER_MS;
        !isLeft();
        ms = Math.min(2 * ms, LONGEST_PAUSE_MS)
      )
        try {
          await told(now, isLeft)
          return
        } catch (cause) {
          if (isLeft()) return
          waits?.(nessa.refusal(cause))
          await pause(ms)
        }
    }
    const run = async () => {
      try {
        for await (const { changes, more } of follow({ signal, onState })) {
          const now = changes.at(-1)
          if (now !== undefined && !more) await tell(now)
        }
      } catch (cause) {
        if (!isLeft()) ended(cause)
      }
    }
    void run()
    return () => leaving.abort()
  }
