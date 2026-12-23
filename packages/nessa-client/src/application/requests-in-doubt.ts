const MAX_REMEMBERED = 1_000

export class RequestsInDoubt {
  private readonly keys = new Set<string>()

  async ask<T>(
    request: { readonly conversationId: string; readonly requestId: string },
    send: () => Promise<T>,
    failure: (
      cause: unknown,
      inDoubt: boolean,
    ) => Error & { readonly uncertain: boolean },
  ): Promise<T> {
    const key = JSON.stringify([request.conversationId, request.requestId])
    try {
      const answer = await send()
      this.keys.delete(key)
      return answer
    } catch (cause) {
      const error = failure(cause, this.keys.has(key))
      if (error.uncertain) this.remember(key)
      else this.keys.delete(key)
      throw error
    }
  }

  private remember(key: string): void {
    this.keys.add(key)
    if (this.keys.size <= MAX_REMEMBERED) return
    const [oldest] = this.keys
    if (oldest !== undefined) this.keys.delete(oldest)
  }
}
