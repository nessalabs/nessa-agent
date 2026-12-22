import { NessaRpcError } from "../application/rpc-error.js"
import type { SessionTransport } from "../application/session-port.js"
import {
  DocErrorCode,
  ProductEvent,
  ProductMethod,
  type DocChanged,
  type DocChangeResult,
  type DocEnded,
  type DocEndReason,
  type DocJoinResult,
  type DocPartResult,
  type DocPerson,
  type DocPresence,
} from "../generated/product.js"
import { checkedEvent } from "../protocol/product-shape.js"
import { checkedRequests } from "./checked-requests.js"
import { fromBase64, toBase64 } from "./transfers.js"

const pieceBytes = 32 * 1024
const readsAtOnce = 4

export type JoinedDoc = {
  /** The join on this connection. It ends with the connection. */
  readonly liveId: string
  /** The Yjs client id to write as, new for each join. */
  readonly writer: number
  readonly canWrite: boolean
  /** How many changes the state holds. */
  readonly head: number
  readonly parts: number
}

export type DocsListener = {
  /** One change by someone else, or its next piece while `more` is true. */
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
  /** An event that could not be read, so something may be missing. */
  unreadable(): void
}

export type DocsApi = {
  /**
   * Join a Markdown document on this connection.
   * @param have - The Yjs state vector of what the caller holds. One too large to send is left out, and the state is then whole.
   */
  join(artifactId: string, have?: Uint8Array): Promise<JoinedDoc>
  /** Read the state of a joined document, once. Its events start with this. */
  state(joined: JoinedDoc): Promise<Uint8Array>
  /**
   * Save one Yjs update. Send one at a time for each joined document. Sending an update twice is harmless.
   * @returns Its place in the document, or undefined when the document already held it.
   */
  change(liveId: string, update: Uint8Array): Promise<number | undefined>
  /** Say where the caller's caret is, or null when it is nowhere. */
  presence(liveId: string, at: Uint8Array | null): Promise<void>
  leave(liveId: string): Promise<void>
  /** Follow every joined document. Returns a function that stops. */
  follow(listener: DocsListener): () => void
}

/** A live document call that failed. Without a `code` the gateway did not answer, and the call may have been done. */
export class NessaDocError extends Error {
  readonly refusal: DocErrorCode | undefined
  readonly code: string | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(DocErrorCode).find((entry) => entry === code)
    super(refusal ? `Live document refused (${refusal})` : "Live document unavailable", {
      cause,
    })
    this.name = "NessaDocError"
    this.refusal = refusal
    this.code = code
  }
}

export function createDocsApi(
  wire: Pick<SessionTransport, "request" | "onEvent">,
): DocsApi {
  const session = checkedRequests(wire)
  const call = async <T>(method: string, params: object): Promise<T> => {
    try {
      return (await session.request(method, params)) as T
    } catch (cause) {
      throw new NessaDocError(cause)
    }
  }
  return {
    join: async (artifactId, have) => {
      const known = have !== undefined && have.length <= pieceBytes
      const joined = await call<DocJoinResult>(ProductMethod.DocJoin, {
        artifactId,
        ...(known ? { have: toBase64(have) } : {}),
      })
      const { liveId, writerId: writer, canWrite, head, parts } = joined
      return { liveId, writer, canWrite, head, parts }
    },
    state: async ({ liveId, parts }) => {
      const read: Uint8Array[] = []
      let next = 0
      const reader = async () => {
        while (next < parts) {
          const part = next++
          const { data } = await call<DocPartResult>(ProductMethod.DocPart, {
            liveId,
            part,
          })
          read[part] = fromBase64(data)
        }
      }
      try {
        await Promise.all(Array.from({ length: readsAtOnce }, reader))
      } catch (cause) {
        next = parts
        throw cause
      }
      const whole = new Uint8Array(read.reduce((sum, part) => sum + part.length, 0))
      let at = 0
      for (const part of read) {
        whole.set(part, at)
        at += part.length
      }
      return whole
    },
    change: async (liveId, update) => {
      const pieces = Math.max(1, Math.ceil(update.length / pieceBytes))
      let seq: number | undefined
      for (let piece = 0; piece < pieces; piece += 1) {
        const from = piece * pieceBytes
        const answer = await call<DocChangeResult>(ProductMethod.DocChange, {
          liveId,
          data: toBase64(update.subarray(from, from + pieceBytes)),
          piece,
          ...(piece + 1 < pieces ? { more: true } : {}),
        })
        seq = answer.seq
      }
      return seq
    },
    presence: async (liveId, at) => {
      const data = toBase64(at ?? new Uint8Array())
      await call(ProductMethod.DocPresence, { liveId, data })
    },
    leave: async (liveId) => {
      await call(ProductMethod.DocLeave, { liveId })
    },
    follow: (listener) => {
      const on = <T>(event: string, read: (payload: T) => () => void) =>
        wire.onEvent(event, (payload) => {
          let told: () => void
          try {
            told = read(checkedEvent(event, payload) as T)
          } catch {
            told = () => listener.unreadable()
          }
          told()
        })
      const stops = [
        on<DocChanged>(
          ProductEvent.DocChanged,
          ({ liveId, seq, data, more = false, by }) => {
            const change = { liveId, seq, data: fromBase64(data), more, by }
            return () => listener.changed(change)
          },
        ),
        on<DocPresence>(
          ProductEvent.DocPresence,
          ({ liveId, writerId: writer, by, here, data }) => {
            const at = data ? { at: fromBase64(data) } : {}
            return () => listener.presence({ liveId, writer, by, here, ...at })
          },
        ),
        on<DocEnded>(
          ProductEvent.DocEnded,
          ({ liveId, reason }) =>
            () =>
              listener.ended(liveId, reason),
        ),
      ]
      return () => stops.forEach((stop) => stop())
    },
  }
}
