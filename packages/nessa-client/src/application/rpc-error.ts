/** Structured RPC failure from a `type: "res"` error frame. */
export class NessaRpcError extends Error {
  readonly code: string
  readonly details: unknown | undefined
  /** The run the gateway answered in, which finds it in the records. */
  readonly runId: string | undefined

  constructor(code: string, message: string, details?: unknown, runId?: string) {
    super(message)
    this.name = "NessaRpcError"
    this.code = code
    this.details = details
    this.runId = runId
  }
}
