import { describe, expect, it } from "vitest"
import { inputId, messageAt, replyId, turnOf } from "./message-turn"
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

describe("[MIDTURN-009] the address of an answer a message joined", () => {
  const splitAnswer = { turnId: "first", ended: true }
  const messages = [
    said("first", { turn: 0 }),
    said("joined", { turn: 1 }),
    replied("joined", { turn: 0, splitAnswer }),
  ]

  it("finds the answer from the turn and from the message that joined it", () => {
    for (const turnId of ["first", "joined"])
      expect(messageAt(messages, { turnId, reply: true })).toBe(messages[2])
    expect(messageAt(messages, { turnId: "first", reply: false })).toBe(messages[0])
  })
})

describe("[THREAD-020|test|names-the-message] the turn a message's link names", () => {
  it.each(["one", "wake:1/a (é)", "a/reply"])("comes back to the message in %s", (id) => {
    const messages = [said(id, { turn: 1 }), replied(id, { turn: 1 })]
    for (const message of messages) {
      const place = turnOf(message)
      expect(place).toEqual({ turnId: id, reply: message.role === "agent" })
      expect(place && messageAt(messages, place)).toBe(message)
    }
  })

  it("is none until the message is a turn", () => {
    expect(turnOf(said("waiting", { waiting: true }))).toBeUndefined()
    expect(
      turnOf(said("sent", { turn: 1, delivery: { state: "sending" } })),
    ).toBeUndefined()
    expect(turnOf(said("note", { turn: 1, role: "note" }))).toBeUndefined()
  })
})
