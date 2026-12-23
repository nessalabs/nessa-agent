import type { Applied } from "../domain/model/call.js"

/** Structured RPC failure from a `type: "res"` error frame. */
export class NessaRpcError extends Error {
  readonly code: string
  readonly details: unknown | undefined
  readonly runId: string | undefined
  readonly applied: Applied | undefined

  constructor(
    code: string,
    message: string,
    details?: unknown,
    runId?: string,
    applied?: Applied,
  ) {
    super(message)
    this.name = "NessaRpcError"
    this.code = code
    this.details = details
    this.runId = runId
    this.applied = applied
  }
}
