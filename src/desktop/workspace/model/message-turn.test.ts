import { describe, expect, it } from "vitest"
import { inputId, messageAt, replyId } from "./message-turn"
import type { Message } from "./transcript"

const said = (turnId: string, more: object = {}): Message => ({
  id: inputId(turnId),
  role: "user",
  at: 1,
  parts: [],
  ...more,
})
const replied = (turnId: string, more: object = {}): Message => ({
  id: replyId(turnId),
  role: "agent",
  at: 1,
  parts: [],
  ...more,
})

describe("[THREAD-018|test|finds-the-message] the message a turn's address names", () => {
  it.each(["one", "wake:1/a (é)", "a/reply"])(
    "finds what was said and answered in %s",
    (turnId) => {
      const messages = [said("other"), said(turnId), replied(turnId)]
      expect(messageAt(messages, { turnId, reply: false })).toBe(messages[1])
      expect(messageAt(messages, { turnId, reply: true })).toBe(messages[2])
    },
  )

  it("takes the other half of a turn that has only one", () => {
    const messages = [said("asked"), replied("told")]
    expect(messageAt(messages, { turnId: "asked", reply: true })).toBe(messages[0])
    expect(messageAt(messages, { turnId: "told", reply: false })).toBe(messages[1])
  })

  it("finds a turn that was sent again under the message it became", () => {
    const again = { retriedAs: ["second", "third"] }
    const messages = [said("first", again), replied("first", again)]
    expect(messageAt(messages, { turnId: "third", reply: true })).toBe(messages[1])
    expect(messageAt(messages, { turnId: "fourth", reply: true })).toBeUndefined()
  })
})
