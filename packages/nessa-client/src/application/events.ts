import type { ClientEventMap } from "../protocol/index.js"

export type NessaClientEvents = ClientEventMap

/** Callback whose payload type is selected by the subscribed event name. */
export type EventHandler<K extends keyof NessaClientEvents> = (
  payload: NessaClientEvents[K],
) => void
