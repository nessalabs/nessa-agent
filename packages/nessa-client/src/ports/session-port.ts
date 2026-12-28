import type { RequestSender } from "./connection.js"
import type { NessaConnectionClosedError } from "./connection-closed-error.js"

export type RequestDeadline = {
  atLeastMs?: number
}

export interface RpcRequester {
  request(method: string, params: unknown, deadline?: RequestDeadline): Promise<unknown>
}

export interface SessionTransport extends RpcRequester, RequestSender {
  readonly isOpen: boolean
  readonly termination: NessaConnectionClosedError | undefined
  onEvent(event: string, handler: (payload: unknown) => void): () => void
  onClose(handler: (error: NessaConnectionClosedError) => void): () => void
  close(): void
}
