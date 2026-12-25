import type { RequestSender } from "./connection.js"
import type { NessaConnectionClosedError } from "./connection-closed-error.js"

/**
 * How long one request waits beyond the connection's configured default: a
 * conversation command must not be abandoned while the gateway is still
 * launching an agent. The floor raises the configured value rather than
 * replacing it.
 */
export type RequestDeadline = {
  /** Wait at least this long, even if the connection is configured for less. */
  atLeastMs?: number
}

/** Narrow request dependency used by typed RPC namespaces. */
export interface RpcRequester {
  /** Send one RPC, optionally bounding this request's deadline. */
  request(method: string, params: unknown, deadline?: RequestDeadline): Promise<unknown>
}

/** Replaceable transport owned by a client connection. */
export interface SessionTransport extends RpcRequester, RequestSender {
  readonly isOpen: boolean
  readonly termination: NessaConnectionClosedError | undefined
  onEvent(event: string, handler: (payload: unknown) => void): () => void
  onClose(handler: (error: NessaConnectionClosedError) => void): () => void
  close(): void
}
