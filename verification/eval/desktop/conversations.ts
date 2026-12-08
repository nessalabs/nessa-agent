import type { PersonClient } from "../src/api.ts"
import { realTimer } from "../src/time.ts"

export async function refusal(promise: Promise<unknown>): Promise<string> {
  try {
    await promise
    return "allowed"
  } catch (error) {
    let code: string | undefined
    let message = "refused"
    for (let each: unknown = error; each; each = (each as { cause?: unknown }).cause) {
      const named = (each as { code?: unknown }).code
      if (typeof named === "string") code = named
      const said = (each as { message?: unknown }).message
      if (typeof said === "string") message = said
    }
    return code ?? message
  }
}

const timer = realTimer()

const POLL_MS = 200

const ENDED: readonly string[] = ["completed", "failed", "cancelled"]

export async function settled(
  client: PersonClient,
  conversationId: string,
  text: string,
  abort: AbortSignal,
  attempts = 300,
): Promise<string | undefined> {
  for (let attempt = 0; attempt < attempts && !abort.aborted; attempt += 1) {
    const view = await client.conversation.read(conversationId)
    const turn = view.messages.find((each) => each.userText === text)
    if (turn?.status && ENDED.includes(turn.status)) return turn.status
    await timer.sleep(POLL_MS, abort)
  }
  return undefined
}

export async function until<T>(
  read: () => Promise<T>,
  holds: (value: T) => boolean,
  abort: AbortSignal,
  attempts = 100,
): Promise<T> {
  let value = await read()
  for (
    let attempt = 0;
    attempt < attempts && !holds(value) && !abort.aborted;
    attempt += 1
  ) {
    await timer.sleep(POLL_MS, abort)
    value = await read()
  }
  return value
}
