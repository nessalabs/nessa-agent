import { describe, expect, it } from "vitest"
import type { ConversationListFollowed } from "../generated/product.js"
import { heldConversationList } from "./held-conversation-list.js"

const row = (conversationId: string, updatedAtMs = 1) => ({
  conversationId,
  title: conversationId,
  preview: "",
  createdAtMs: 0,
  updatedAtMs,
  archived: false,
})
const theirs = (conversationId: string, updatedAtMs = 1) => ({
  ...row(conversationId, updatedAtMs),
  running: false,
})
const busy = (part: number, of: number, ...ids: string[]) => ({
  live: {
    part,
    of,
    serverNowMs: 0,
    conversations: ids.map((conversationId) => ({ conversationId, running: true })),
  },
})
const shared = (part: number, of: number, complete: boolean, ...ids: string[]) => ({
  shared: { part, of, complete, conversations: ids.map((id) => theirs(id)) },
})

function holding(...first: ConversationListFollowed[]) {
  const held = heldConversationList()
  held.take({ start: true, changes: first })
  return {
    then: (...changes: ConversationListFollowed[]) =>
      held.take({ start: false, changes }),
    startOver: (...changes: ConversationListFollowed[]) =>
      held.take({ start: true, changes }),
    ids: () => held.rows().map((one) => one.conversationId),
    running: () =>
      held
        .rows()
        .filter((one) => one.running)
        .map((one) => one.conversationId),
  }
}

describe("[FOLLOW-032|test|held-in-the-client] the list a client holds", () => {
  it("is newest first and moves with each change", () => {
    const list = holding({ rows: [row("a", 1), row("b", 2)] })
    expect(list.ids()).toEqual(["b", "a"])
    list.then({ rows: [row("a", 3)] }, { removed: "b" }, { rows: [row("c", 2)] })
    expect(list.ids()).toEqual(["a", "c"])
    list.startOver({ rows: [row("d")] })
    expect(list.ids()).toEqual(["d"])
  })

  it("says what runs once every part of it came", () => {
    const list = holding(busy(0, 1, "a"), { rows: [row("a"), row("b"), row("c")] })
    expect(list.running()).toEqual(["a"])
    list.then(busy(0, 2, "b"))
    expect(list.running()).toEqual(["a"])
    list.then(busy(1, 2, "c"))
    expect(list.running()).toEqual(["b", "c"])
    list.then(busy(1, 2))
    expect(list.running()).toEqual(["b"])
    list.then(busy(0, 1))
    expect(list.running()).toEqual([])
  })

  it("keeps the chats shared from elsewhere that could not be read now", () => {
    const list = holding(shared(0, 2, true, "x"), { rows: [row("a")] })
    expect(list.ids()).toEqual(["a"])
    list.then(shared(1, 2, true, "y"))
    expect(list.ids()).toEqual(["a", "x", "y"])
    list.then(shared(0, 1, false, "z"))
    expect(list.ids()).toEqual(["a", "x", "y", "z"])
    list.startOver(shared(0, 1, false), { rows: [row("a")] })
    expect(list.ids()).toEqual(["a", "x", "y", "z"])
    list.then(shared(0, 1, true, "z"))
    expect(list.ids()).toEqual(["a", "z"])
  })

  it("shows a chat it owns once, as its own", () => {
    const list = holding(shared(0, 1, true, "a"), { rows: [row("a", 7)] })
    expect(list.ids()).toEqual(["a"])
    list.then({ removed: "a" })
    expect(list.ids()).toEqual(["a"])
  })
})
