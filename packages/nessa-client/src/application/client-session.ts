import type { ProductSessionReady } from "../protocol/product-types.js"
import type { ConnectionState } from "./managed-session.js"
import type { RpcRequester } from "../ports/session-port.js"

export interface ClientSession extends RpcRequester {
  readonly state: ConnectionState
  readonly ready: ProductSessionReady | undefined
  readonly url: string | undefined
  onEvent(event: string, handler: (payload: unknown) => void): () => void
  onState(handler: (state: ConnectionState) => void): () => void
  onClose(handler: (error: Error) => void): () => void
  close(): void
}
