export class RetryableConnectError extends Error {
  readonly runId: string | undefined

  constructor(message: string, runId?: string) {
    super(message)
    this.runId = runId
  }
}
