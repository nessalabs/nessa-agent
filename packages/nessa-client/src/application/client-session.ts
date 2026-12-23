import type { ProductSessionReady } from "../protocol/product-types.js"
import type { ConnectionState } from "./managed-session.js"
import type { RpcRequester } from "./session-port.js"

/**
 * The session a client's API objects share. `ManagedSession` is the one over a
 * WebSocket; `PageSession` is the one a plugin's page has, relayed by the window
 * that shows it.
 */
export interface ClientSession extends RpcRequester {
  readonly state: ConnectionState
  readonly ready: ProductSessionReady | undefined
  readonly url: string | undefined
  onEvent(event: string, handler: (payload: unknown) => void): () => void
  onState(handler: (state: ConnectionState) => void): () => void
  onClose(handler: (error: Error) => void): () => void
  close(): void
}
