import { describe, expect, it } from "vitest"
import { createConversationListApi } from "./conversation-list-api.js"
import { followed } from "./testing/followed.js"

const id = (at: number) => `00000000-0000-4000-8000-00000000000${at}`
const row = (at: number) => ({
  conversationId: id(at),
  title: "t",
  preview: "p",
  createdAtMs: 1,
  updatedAtMs: at,
  archived: false,
})
const live = { part: 0, of: 1, serverNowMs: 5, conversations: [] as object[] }
const shared = { part: 0, of: 1, complete: true, conversations: [] as object[] }

describe("following the list of chats", () => {
  it("[FOLLOW-032|test|read-in-the-client] asks for active or archived chats and gives each change", async () => {
    const { connection, follower } = followed()
    const list = createConversationListApi(follower).follow({ archived: false })
    const first = list.next()
    expect(connection.sends).toMatchObject([
      { method: "conversation.followList", params: { followId: "f1", archived: false } },
    ])
    const changes = [
      { live: { ...live, conversations: [{ conversationId: id(1), running: true }] } },
      { shared },
      { rows: [row(1), row(2)] },
      { removed: id(1) },
    ]
    changes.forEach((change, at) =>
      connection.say("changed", {
        followId: "f1",
        change,
        place: "p",
        ...(at === 0 ? { whole: true } : {}),
        ...(at < changes.length - 1 ? { more: true } : {}),
      }),
    )
    const given = [(await first).value, (await list.next()).value]
    expect(given.flatMap((step) => step?.changes)).toEqual(changes)
    await list.return()
  })

  it("[FOLLOW-032|test|read-in-the-client] throws what it cannot read", async () => {
    const one = { conversationId: id(1), running: false }
    for (const change of [
      {},
      { removed: id(1), live },
      { rows: [{ ...row(1), archived: true }] },
      { rows: [row(1), row(1)] },
      { rows: [{ ...row(1), conversationId: "elsewhere" }] },
      { live: { ...live, part: 1 } },
      { live: { ...live, conversations: [one, one] } },
      { live: { ...live, conversations: [{ ...one, runningSinceMs: 1 }] } },
      { shared: { ...shared, conversations: [{ ...row(1), archived: true }] } },
    ]) {
      const { connection, follower } = followed()
      const next = createConversationListApi(follower).follow().next()
      connection.say("changed", { followId: "f1", whole: true, place: "p", change })
      await expect(next, JSON.stringify(change)).rejects.toThrow()
    }
  })
})
