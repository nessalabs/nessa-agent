import type { Applied } from "../domain/model/call.js"

const MAX_REMEMBERED = 1_000

type FailedRequest = Error &
  ({ readonly uncertain: boolean } | { readonly applied: Applied })

const mayHaveHappened = (error: FailedRequest): boolean =>
  "applied" in error ? error.applied !== "no" : error.uncertain

export class RequestsInDoubt {
  private readonly keys = new Set<string>()

  async ask<T>(
    request: {
      readonly conversationId: string
      readonly requestId: string
      readonly messageId?: string
    },
    send: () => Promise<T>,
    failure: (cause: unknown, inDoubt: boolean) => FailedRequest,
  ): Promise<T> {
    const { conversationId, requestId, messageId } = request
    const keys = [JSON.stringify([conversationId, "request", requestId])]
    if (messageId !== undefined)
      keys.push(JSON.stringify([conversationId, "message", messageId]))
    try {
      const answer = await send()
      this.forget(keys)
      return answer
    } catch (cause) {
      const error = failure(
        cause,
        keys.some((key) => this.keys.has(key)),
      )
      if (mayHaveHappened(error)) this.remember(keys)
      else this.forget(keys)
      throw error
    }
  }

  private forget(keys: readonly string[]): void {
    for (const key of keys) this.keys.delete(key)
  }

  private remember(keys: readonly string[]): void {
    for (const key of keys) this.keys.add(key)
    for (const oldest of this.keys) {
      if (this.keys.size <= MAX_REMEMBERED) return
      this.keys.delete(oldest)
    }
  }
}
