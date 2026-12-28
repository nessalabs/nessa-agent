import type { PersonClient } from "../src/api.ts"
import { waitFor } from "../src/index.ts"

export async function refusal(promise: Promise<unknown>): Promise<string> {
  try {
    await promise
    return "allowed"
  } catch (error) {
    let code: string | undefined
    let message = "refused"
    for (let each: unknown = error; each; each = (each as { cause?: unknown }).cause) {
      const { code: thrown, refusal: refused } = each as {
        code?: unknown
        refusal?: unknown
      }
      const named = thrown ?? refused
      if (typeof named === "string") code = named
      const said = (each as { message?: unknown }).message
      if (typeof said === "string") message = said
    }
    return code ?? message
  }
}

const ENDED: readonly string[] = ["completed", "failed", "cancelled"]

export async function settled(
  client: PersonClient,
  conversationId: string,
  text: string,
  abort: AbortSignal,
): Promise<string | undefined> {
  const turn = await waitFor(
    async () =>
      (await client.sessions.get({ sessionId: conversationId })).messages.find(
        (each) => each.userText === text,
      ),
    (found) => found?.status !== undefined && ENDED.includes(found.status),
    abort,
    `the turn ${JSON.stringify(text)} in ${conversationId} to end`,
  )
  return turn?.status
}
