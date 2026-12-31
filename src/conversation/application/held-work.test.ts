import { expect, it } from "vitest"

import {
  AttachmentResource,
  contentText,
  contentQuotes,
  conversation,
  textContent,
  type UserTurn,
} from "../model"
import { heldWork, readHeldWork, restoreHeldWork, wouldLoseWork } from "./held-work"
import type { MessageEdit } from "../model/message-edit"
import { emptyLocalTabs, type LocalTabs } from "./local-tabs"

const server = "0b8f1c2e-1111-4a4a-8b8b-000000000001"

const file = (name: string, mimeType: string, path: string | null) => ({
  type: "file" as const,
  placementId: `p-${name}`,
  resource: AttachmentResource.create({
    name,
    mimeType,
    size: 4,
    previewUrl: "blob:x",
    path,
  }),
  upload: { status: "not-started" as const },
})

const sent = (id: string, receipt: UserTurn["receipt"]): UserTurn => ({
  id,
  from: "user",
  content: textContent(`words of ${id}`),
  receipt,
  turnId: `turn-${id}`,
  actionId: `action-${id}`,
  mode: "queued",
})

const again = (tabs: LocalTabs, into: LocalTabs = emptyLocalTabs()) => {
  const held = readHeldWork(JSON.stringify(heldWork(tabs, [])))
  if (!held) throw new Error("nothing was held")
  return restoreHeldWork(into, held)
}

it("brings back tabs, titles, typed words and the open tab (PANELWATCH-002)", () => {
  const pasted = { type: "pasted-text" as const, id: "x", text: "a long paste" }
  const back = again({
    ...emptyLocalTabs(),
    conversations: [
      { ...conversation("c7"), draft: [...textContent("half "), pasted] },
      {
        ...conversation("c9"),
        title: "Trip",
        titleEdited: true,
        serverConversationId: server,
        serverReady: true,
        draft: [
          ...textContent("see this"),
          file("a.txt", "text/plain", "/a.txt"),
          file("shot.png", "image/png", null),
        ],
      },
    ],
    activeId: "c9",
  })
  const [first, second] = back.conversations
  expect(first?.draft).toEqual([...textContent("half "), pasted])
  expect(back.activeId).toBe(second?.id)
  expect(second).toMatchObject({
    title: "Trip",
    titleEdited: true,
    serverConversationId: server,
    serverReady: true,
    error:
      "The panel had to open again. Your text is here, but attach the picture again.",
  })
  expect(second?.draft.map((part) => part.type)).toEqual(["text", "file"])
})

it("keeps what was not confirmed under its own id, and nothing the gateway holds (PANELWATCH-002)", () => {
  const back = again({
    ...emptyLocalTabs(),
    conversations: [
      {
        ...conversation("c1"),
        serverConversationId: server,
        turns: [
          sent("t1", "delivered"),
          sent("t2", "failed"),
          sent("t3", "sending"),
          sent("t4", "accepted"),
        ],
        draft: textContent("words of t2"),
        draftTurn: "t2",
      },
    ],
    activeId: "c1",
  })
  const [chat] = back.conversations
  expect(
    chat?.turns.map((turn) => turn.from === "user" && [turn.turnId, turn.receipt]),
  ).toEqual([
    ["turn-t2", "failed"],
    ["turn-t3", "unknown"],
  ])
  expect(chat?.draftTurn).toBe(chat?.turns[0]?.id)
})

it("names every tab as it was, and lets the gateway name it later (PANELWATCH-002)", () => {
  const back = again({
    ...emptyLocalTabs(),
    conversations: [
      { ...conversation("c1"), title: "Trip" },
      { ...conversation("c2"), title: "Budget", serverConversationId: server },
    ],
    activeId: "c1",
  })
  expect(back.conversations.map(({ title }) => title)).toEqual(["Trip", "Budget"])
  expect(back.conversations.some(({ titleEdited }) => titleEdited)).toBe(false)
})

it("keeps a message that waited in a tab of its own, and says it was not sent (PANELWATCH-002)", () => {
  const back = again({
    ...emptyLocalTabs(),
    conversations: [
      conversation("c1"),
      { ...conversation("c2"), draft: textContent("do this too"), sendsWhenReady: true },
    ],
    activeId: "c1",
  })
  const [, beside] = back.conversations
  expect(beside?.draft).toEqual(textContent("do this too"))
  expect(beside?.error).toBe("The panel had to open again before this message was sent.")
  expect(beside?.sendsWhenReady).toBeUndefined()
})

it("brings quoted words back, each with a name of its own (PANELWATCH-002)", () => {
  const quote = { type: "quote", id: "p1", quote: "the cache", comment: "why?" } as const
  const back = again({
    ...emptyLocalTabs(),
    conversations: [{ ...conversation("c1"), draft: [quote, { ...quote, id: "p2" }] }],
    activeId: "c1",
  })
  const quotes = contentQuotes(back.conversations[0]?.draft ?? [])
  expect(quotes.map(({ quote, comment }) => [quote, comment])).toEqual([
    ["the cache", "why?"],
    ["the cache", "why?"],
  ])
  expect(new Set(quotes.map(({ id }) => id)).size).toBe(2)
})

it("puts late words beside what the person has begun since (PANELWATCH-002)", () => {
  const old = {
    ...emptyLocalTabs(),
    conversations: [
      {
        ...conversation("c1"),
        serverConversationId: server,
        draft: textContent("half a thought"),
        turns: [sent("t1", "sending"), sent("t2", "failed")],
      },
      { ...conversation("c2"), draft: textContent("a second one") },
    ],
    activeId: "c2",
  }
  const since = {
    ...emptyLocalTabs(),
    conversations: [
      {
        ...conversation("c0"),
        title: "Named since",
        titleEdited: true,
        serverReady: true,
        draftReset: 3,
        serverConversationId: server,
        draft: textContent("typed since"),
        turns: [sent("t1", "delivered")],
      },
      { ...conversation("c3"), draft: textContent("a new chat") },
      conversation("c4"),
    ],
    activeId: "c0",
  }
  const back = again(old, since)
  const words = back.conversations.map(({ draft }) => contentText(draft))
  expect(words).toEqual(["half a thought\n\ntyped since", "a second one", "a new chat"])
  expect(back.activeId).toBe("c0")
  expect(back.conversations[0]).toMatchObject({
    title: "Named since",
    titleEdited: true,
    serverReady: true,
    draftReset: 4,
  })
  expect(
    back.conversations[0]?.turns.map((turn) => turn.from === "user" && turn.turnId),
  ).toEqual(["turn-t1", "turn-t2"])
  expect(new Set(back.conversations.map(({ id }) => id)).size).toBe(3)
})

it("starts plainly when the copy cannot be read", () => {
  for (const text of ["", "{", "null", "[]", '{"chats":[]}'])
    expect(readHeldWork(text)).toBeUndefined()
})

it("[PANELAPP-012|test|words-not-sent-are-kept] says what only the page holds would be lost", () => {
  const chat = conversation("c1")
  const holds = (...conversations: LocalTabs["conversations"]) =>
    wouldLoseWork({ ...emptyLocalTabs(), conversations }, [])
  const settled = {
    ...chat,
    serverConversationId: server,
    turns: [sent("a", "accepted")],
  }
  expect(holds(chat, settled)).toBe(false)
  expect(holds(chat, { ...chat, draft: textContent("Half a th") })).toBe(true)
  for (const receipt of ["sending", "unknown", "failed"] as const)
    expect(holds({ ...chat, turns: [sent("a", receipt)] })).toBe(true)
  expect(holds({ ...chat, phase: "starting", pending: "hello" })).toBe(true)
  const edit = { text: "Better" } as unknown as MessageEdit
  expect(wouldLoseWork(emptyLocalTabs(), [["view", edit]])).toBe(true)
})
