import type { NessaPage } from "@nessa/client"

type Follow = NessaPage["client"]["workflows"]["followList"]
export type FollowOptions = Pick<NonNullable<Parameters<Follow>[0]>, "signal" | "onState">

interface Heard<Told> {
  readonly told: (now: Told, isLeft: () => boolean) => unknown
  readonly waits?: (code: string | undefined) => void
  readonly ended: (cause: unknown) => void
}

export function keepUp<Told>(
  follow: (
    options: FollowOptions,
  ) => AsyncIterable<{ readonly changes: readonly Told[] }>,
  { told, waits, ended }: Heard<Told>,
): () => void {
  const leaving = new AbortController()
  const { signal } = leaving
  const isLeft = () => signal.aborted
  const onState: FollowOptions["onState"] = (state, code) => {
    if (state === "waiting" && !isLeft()) waits?.(code)
  }
  const run = async () => {
    try {
      for await (const { changes } of follow({ signal, onState })) {
        const now = changes.at(-1)
        if (now !== undefined) await told(now, isLeft)
      }
    } catch (cause) {
      if (!isLeft()) ended(cause)
    }
  }
  void run()
  return () => leaving.abort()
}
