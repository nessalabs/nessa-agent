import type { PlaceScreen } from "./screen-card"
import type { Spot } from "../model/card"

export interface Ask {
  readonly id: number
  readonly words: string
  readonly seen: boolean
  readonly near: Spot
  readonly screen: Omit<PlaceScreen, "reach"> | null
}

export interface AskSource {
  next(): Promise<Ask | null>
  picture(id: number): Promise<File | null>
  taken(id: number): Promise<void>
  notSent(): Promise<void>
}

export function sendAsks(
  source: AskSource,
  send: (
    ask: Ask,
    picture: File | null,
    handedOver: () => Promise<void>,
  ) => Promise<boolean>,
): () => void {
  let running = false
  let again = false
  const run = async () => {
    for (let ask = await source.next(); ask; ask = await source.next()) {
      const picture = ask.seen ? await source.picture(ask.id) : null
      const handedOver = () => source.taken(ask.id)
      const sent = await send(ask, picture, handedOver).catch((error: unknown) => {
        console.warn("Ask: not sent", error)
        return false
      })
      await handedOver()
      if (!sent) await source.notSent()
    }
  }
  return () => {
    again = true
    if (running) return
    running = true
    void (async () => {
      while (again) {
        again = false
        await run().catch((error: unknown) =>
          console.warn("Ask: what was asked could not be read", error),
        )
      }
      running = false
    })()
  }
}
