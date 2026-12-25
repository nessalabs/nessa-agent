import type { Outboxes, Place } from "@nessalabs/nessa-sync-web"

export const FIRST_LOOK_AGAIN_MS = 2_000
export const LOOK_AGAIN_MS = 5 * 60_000

export function createCourier({
  left,
  knows,
  send,
  after,
}: {
  left: Outboxes["left"]
  knows: (scope: string) => boolean
  send: (place: Place) => Promise<void>
  after: (ms: number, run: () => void) => () => void
}): { look(): void } {
  const onTheirWay = new Set<string>()
  let cancel: (() => void) | undefined

  const lookOnce = async () => {
    for (const { scope, stream } of await left()) {
      if (!knows(scope)) continue
      const name = JSON.stringify([scope, stream])
      if (onTheirWay.has(name)) continue
      onTheirWay.add(name)
      void send({ scope, stream }).finally(() => onTheirWay.delete(name))
    }
  }

  const lookAndWait = (ms: number) => {
    cancel?.()
    cancel = after(ms, () => lookAndWait(Math.min(ms * 4, LOOK_AGAIN_MS)))
    lookOnce().catch((cause: unknown) => {
      console.error("What is left to send can't be read", cause)
    })
  }

  return { look: () => lookAndWait(FIRST_LOOK_AGAIN_MS) }
}
