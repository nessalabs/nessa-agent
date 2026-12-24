import { fromBase64 } from "./base64.js"
import {
  ProductEvent,
  type DocChanged,
  type DocEnded,
  type DocEndReason,
  type DocPerson,
  type DocPresence,
} from "../generated/product.js"
import type { SessionTransport } from "../ports/session-port.js"
import { checkedEvent } from "../protocol/product-shape.js"

export type DocsListener = {
  changed(change: {
    liveId: string
    seq: number
    data: Uint8Array
    more: boolean
    by: DocPerson
  }): void
  presence(who: {
    liveId: string
    writer: number
    by: DocPerson
    here: boolean
    at?: Uint8Array
  }): void
  ended(liveId: string, reason: DocEndReason): void
  unreadable(): void
}

export type DocEvents = { follow(listener: DocsListener): () => void }

export const docEvents = (wire: Pick<SessionTransport, "onEvent">): DocEvents => ({
  follow: (listener) => {
    const on = <T>(event: string, read: (payload: T) => () => void) =>
      wire.onEvent(event, (payload) => {
        let told: () => void
        try {
          told = read(checkedEvent(event, payload) as T)
        } catch {
          told = () => {
            if (event !== ProductEvent.DocsPresenceChanged) listener.unreadable()
          }
        }
        told()
      })
    const stops = [
      on<DocChanged>(
        ProductEvent.DocsChanged,
        ({ liveId, seq, data, more = false, by }) => {
          const change = { liveId, seq, data: fromBase64(data), more, by }
          return () => listener.changed(change)
        },
      ),
      on<DocPresence>(
        ProductEvent.DocsPresenceChanged,
        ({ liveId, writerId: writer, by, here, data }) => {
          const at = data ? { at: fromBase64(data) } : {}
          return () => listener.presence({ liveId, writer, by, here, ...at })
        },
      ),
      on<DocEnded>(
        ProductEvent.DocsFollowEnded,
        ({ liveId, reason }) =>
          () =>
            listener.ended(liveId, reason),
      ),
    ]
    return () => stops.forEach((stop) => stop())
  },
})
