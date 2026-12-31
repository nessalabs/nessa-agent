export class RetryableConnectError extends Error {
  readonly runId: string | undefined

  constructor(message: string, runId?: string, options?: ErrorOptions) {
    super(message, options)
    this.runId = runId
  }
}
