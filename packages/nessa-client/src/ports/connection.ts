import type { NessaConnectionClosedError } from "./connection-closed-error.js"
import type { NessaRequestTooLargeError } from "./request-too-large-error.js"
import type { RetryableConnectError } from "./retryable-connect-error.js"
import type { NessaRpcError } from "./rpc-error.js"

export type SendNews =
  | { type: "answered"; payload: unknown }
  | { type: "refused"; error: NessaRpcError }
  | { type: "lost"; error: NessaConnectionClosedError | NessaRpcError }
  | {
      type: "not_sent"
      reason: "not_connected"
      error: NessaConnectionClosedError | RetryableConnectError | NessaRpcError
    }
  | { type: "not_sent"; reason: "too_large"; error: NessaRequestTooLargeError }

export type Sent = { readonly runId: string; forget(): void }

export interface RequestSender {
  send(
    method: string,
    params: unknown,
    hear: (news: SendNews) => void,
    atLeastMs?: number,
  ): Sent
}

export type Peer = {
  readonly gatewayId: string
  readonly organizationId: string
  readonly principalId: string
}

export type Link =
  | { readonly status: "connected"; readonly peer: Peer; readonly sender: RequestSender }
  | { readonly status: "not_connected" }
  | { readonly status: "closed" }

export interface Connection {
  look(): Link
  onChange(handler: () => void): () => void
  onEvent(event: string, handler: (payload: unknown) => void): () => void
}
