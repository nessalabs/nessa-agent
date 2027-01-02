import { expect, it } from "vitest"
import { chatActNote, type ChatAct, type ChatActFailure } from "./chat-act"

const acts: readonly ChatAct[] = [
  "stop",
  "pin",
  "archive",
  "rename",
  "fork",
  "side-chat",
  "delete",
]
const failure = (change: Partial<ChatActFailure> = {}): ChatActFailure => ({
  act: "delete",
  sessionId: "a",
  title: "My chat",
  outcome: "refused",
  reason: "not-ready",
  ...change,
})

it.each(acts)(
  "[TOAST-007|test|told-apart] %s refused and %s unanswered differ",
  (act) => {
    const refused = chatActNote(failure({ act }))
    const unknown = chatActNote(
      failure({ act, outcome: "unknown", reason: "unavailable" }),
    )
    expect(unknown.key).toBe(refused.key)
    expect(unknown.title).not.toBe(refused.title)
    expect(refused.title).toMatch(/^Couldn’t /)
    expect(unknown.title).not.toMatch(/^Couldn’t /)
    expect(unknown.body).toBe("My chat. Nessa got no answer. Check before you try again.")
  },
)

it("names a chat without a title, and cuts a long one", () => {
  expect(chatActNote(failure({ title: "  " })).body).toMatch(/^New chat\. /)
  const long = chatActNote(failure({ title: "🦊".repeat(80) })).body
  expect(long.startsWith(`${"🦊".repeat(60)}….`)).toBe(true)
})

it("keeps the same action on two chats apart", () => {
  expect(chatActNote(failure()).key).not.toBe(
    chatActNote(failure({ sessionId: "b" })).key,
  )
})
