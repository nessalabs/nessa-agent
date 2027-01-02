import { MessagesErrorCode, MessagesNotSentWhy, Refusal } from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import type { SendingEnded } from "../../model/sending"
import { sendText } from "./send-text"

const text = { sessionId: "session", viewId: "view", version: "1.0", text: "Late" }
const refusal = (code: string, applied: "no" | "unknown", details?: unknown) =>
  new Refusal("messages.send", code, applied, { message: code, listed: true, details })

it("[CHATVIEW-044|test|one-press-one-text] names the card and the words, and nobody to send to", async () => {
  const send = vi.fn(async () => ({ outcome: "sent" as const, text: "Later" }))
  const ended = await sendText({ messages: { send } }, text)
  expect(ended).toEqual({ kind: "sent", text: "Later" })
  expect(send).toHaveBeenCalledWith(text, { requestId: expect.any(String) })
})

it.each<[Refusal, SendingEnded]>([
  [refusal("revision_moved", "no"), { kind: "notSent", why: "changed" }],
  [refusal("not_allowed", "no"), { kind: "notSent", why: "elsewhere" }],
  [refusal("temporarily_unavailable", "no"), { kind: "notSent", why: "failed" }],
  [
    refusal(MessagesErrorCode.MessagesNotSent, "no", {
      why: MessagesNotSentWhy.NotAllowed,
    }),
    { kind: "notSent", why: "refused" },
  ],
  ...[undefined, null, {}, { why: "toString" }, { why: "__proto__" }, { why: "new" }].map(
    (details): [Refusal, SendingEnded] => [
      refusal(MessagesErrorCode.MessagesNotSent, "no", details),
      { kind: "notSent", why: "failed" },
    ],
  ),
])("[CHATVIEW-044|test|not-sent] says what a refusal means: %s", async (cause, ended) => {
  const messages = { send: vi.fn().mockRejectedValue(cause) }
  expect(await sendText({ messages }, text)).toEqual(ended)
})

it("[CHATVIEW-044|test|not-sent] leaves an answer that may have gone out unsure", async () => {
  const cause = refusal("temporarily_unavailable", "unknown")
  const messages = { send: vi.fn().mockRejectedValue(cause) }
  await expect(sendText({ messages }, text)).rejects.toBe(cause)
})
