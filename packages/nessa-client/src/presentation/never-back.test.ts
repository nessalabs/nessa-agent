import "../protocol/product-shapes-at-once.js"
import { describe, expect, it } from "vitest"
import fixtures from "../../../../protocol/product/fixtures.json"
import { clientFollows } from "./client-follows.js"
import { followed } from "./testing/followed.js"

const view = fixtures.SessionView
const cursor = { incarnation: "one", position: "1" }
const { sessionId } = view
const at = (position: string, incarnation = cursor.incarnation) => ({
  incarnation,
  position,
})
const told = (change: object, more = false) => ({
  followId: "f1",
  whole: true,
  change,
  ...(more && { more }),
})

describe("following a chat's view", () => {
  it("[FOLLOW-033|test|never-taken-back] passes over a view behind the whole one shown, also a whole one", async () => {
    const { connection, follower } = followed()
    const api = clientFollows(follower).sessions
    const views = api.followView(sessionId, { shown: at("500") })
    const positions: string[] = []
    let answers = 0
    const reading = (async () => {
      for await (const { changes } of views) {
        answers += 1
        positions.push(...changes.map((change) => change.cursor.position))
      }
    })()
    const parts: [object, boolean?][] = [
      [{ cursor: at("400"), view }, true],
      [{ cursor: at("64"), view }],
      [{ cursor: at("500"), view }],
      [{ cursor: at("1000"), view }],
      [{ cursor: at("999"), view }],
      [{ cursor: at("1", "another"), view }],
    ]
    for (const part of parts) {
      connection.say("changed", told(...part))
      await new Promise((done) => setTimeout(done, 0))
    }
    await views.return()
    await reading
    expect(positions).toEqual(["500", "1000", "1"])
    expect(answers).toBe(5)
  })

  it.each([
    { cursor, view: { ...view, sessionId: "00000000-0000-4000-8000-000000000099" } },
    { cursor: at("x"), view },
    { cursor, view: { ...view, messages: "none" } },
  ])(
    "[FOLLOW-033|test|never-taken-back] throws what is no view of this chat: %#",
    async (change) => {
      const { connection, follower } = followed()
      const next = clientFollows(follower).sessions.followView(sessionId).next()
      connection.say("changed", told(change))
      await expect(next).rejects.toThrow()
    },
  )
})
