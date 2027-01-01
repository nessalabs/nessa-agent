import { textContent } from "../../model"
import { describe, expect, it } from "vitest"
import { emptyLocalTabs } from "../local-tabs"
import { UNTITLED } from "../queries/roster"
import {
  beginSend,
  closeConversation,
  chooseModel,
  failSend,
  openConversation,
  openListed,
  setActive,
  setDraft,
} from "./index"
const identity = {
  conversationId: "c0",
  executionId: "execution",
  actionId: "action",
  mode: "queued" as const,
}

describe("local submission evidence", () => {
  it("sends an answer beside the draft, which keeps what was being written", () => {
    const writing = setDraft(emptyLocalTabs(), {
      id: "c0",
      draft: textContent("half a thought"),
    })
    const answered = beginSend(writing, {
      ...identity,
      content: textContent("Ship"),
      besideDraft: true,
    })
    expect(answered.conversations[0]!.turns.at(-1)).toMatchObject({
      from: "user",
      content: textContent("Ship"),
    })
    expect(answered.conversations[0]!.draft).toEqual(textContent("half a thought"))
    expect(answered.conversations[0]!.draftReset).toBeUndefined()
    const sent = beginSend(writing, { ...identity, content: textContent("Ship") })
    expect(sent.conversations[0]!.draft).toEqual([])
    expect(sent.conversations[0]!.draftReset).toBe(1)
  })
  it("[PANELASK-019|test|the-card-is-there-at-once] a message carries what it answers from the moment it is sent", () => {
    const answered = {
      askId: "0".repeat(32),
      question: "Ship?",
      options: ["Ship"],
    }
    const sent = beginSend(emptyLocalTabs(), {
      ...identity,
      content: textContent("Ship"),
      asked: answered,
    })
    expect(sent.conversations[0]!.turns[0]).toMatchObject({
      answered: { ...answered, picked: 0 },
    })
    const plain = beginSend(emptyLocalTabs(), {
      ...identity,
      content: textContent("Ship"),
    })
    expect(plain.conversations[0]!.turns[0]).not.toHaveProperty("answered")
  })
  it("[PANELASK-019|test|one-answer-for-a-decision] words that may be the answer, or wait for another model, keep the next message from being drawn as the answer", () => {
    const asked = { askId: "0".repeat(32), question: "Ship?", options: ["Ship"] }
    const unsure = { ...identity, content: textContent("ship"), asked }
    const held = {
      ...unsure,
      content: textContent("Ship"),
      model: { selection: { agent: "claude", modelId: "next" } },
    }
    for (const first of [unsure, held]) {
      const both = beginSend(beginSend(emptyLocalTabs(), first), {
        ...identity,
        executionId: "second",
        actionId: "second-action",
        content: textContent("After lunch"),
        asked,
      })
      expect(both.conversations[0]!.turns).toHaveLength(2)
      for (const turn of both.conversations[0]!.turns)
        expect(turn).not.toHaveProperty("answered")
    }
  })
  it("preserves exact content and permits a second queued draft", () => {
    const content = textContent("  code\n ")
    const pending = beginSend(emptyLocalTabs(), { ...identity, content })
    expect(pending.conversations[0]!.title).toBe("New chat")
    expect(pending.conversations[0]!.turns[0]).toMatchObject({
      from: "user",
      content,
      receipt: "sending",
      turnId: "execution",
      actionId: "action",
    })
    const second = beginSend(pending, {
      ...identity,
      executionId: "second",
      actionId: "second-action",
      content: textContent("next"),
    })
    expect(second.conversations[0]!.turns).toHaveLength(2)
  })
  it("records uncertain delivery on the affected user turn without inventing assistant output", () => {
    const pending = beginSend(emptyLocalTabs(), {
      ...identity,
      content: textContent("hello"),
    })
    const failed = failSend(pending, "c0", "execution", "offline", { kind: "uncertain" })
    expect(failed.conversations[0]!.turns).toHaveLength(1)
    expect(failed.conversations[0]!.turns[0]).toMatchObject({
      receipt: "unknown",
      error: "offline",
    })
  })
  const refused = { kind: "refused", reupload: false } as const

  it("returns to idle after confirmed rejection without offering unknown-delivery retry", () => {
    const pending = beginSend(emptyLocalTabs(), {
      ...identity,
      content: textContent("hello"),
    })
    const failed = failSend(pending, "c0", "execution", "Agent not configured", refused)
    expect(failed.conversations[0]!.phase).toBe("idle")
    expect(failed.conversations[0]!.turns[0]).toMatchObject({
      receipt: "failed",
      error: "Agent not configured",
    })
  })
  it("does not consume an empty draft", () => {
    const tabs = emptyLocalTabs()
    expect(beginSend(tabs, { ...identity, content: textContent(" ") })).toBe(tabs)
  })
})

describe("openConversation / closeConversation", () => {
  it("keeps conversation ids off the turn counter", () => {
    const opened = openConversation(emptyLocalTabs())
    expect(opened.conversations.map((item) => item.id)).toEqual(["c0", "c1"])
    expect(opened.activeId).toBe("c1")
  })

  it("preserves a draft when staging has already created the conversation", () => {
    const existing = emptyLocalTabs()
    const draft = textContent("Message waiting for an uploaded image")
    const selection = {
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "ask" as const,
    }
    const next = chooseModel(
      {
        ...existing,
        conversations: existing.conversations.map((item) => ({
          ...item,
          serverConversationId: "saved-id",
          draft,
        })),
      },
      selection,
    )
    expect(next.conversations).toHaveLength(1)
    expect(next.conversations[0]).toMatchObject({
      serverConversationId: "saved-id",
      draft,
      stagedModel: { agent: "claude", modelId: "claude-sonnet-5" },
    })
  })

  it("keeps an unsent draft when its model changes", () => {
    const tabs = emptyLocalTabs()
    const selection = {
      agent: "codex",
      model: "gpt-6-astra",
      approvalMode: "ask" as const,
    }
    const next = chooseModel(tabs, selection)
    expect(next.conversations).toHaveLength(1)
    expect(next.conversations[0]?.selection).toEqual(selection)
    expect(next.activeId).toBe("c0")
  })

  it("holds a pick for the next message once a turn has started, even before a server identity arrives", () => {
    const pending = beginSend(emptyLocalTabs(), {
      ...identity,
      content: textContent("Already sending"),
    })
    const selection = {
      agent: "codex",
      model: "gpt-6-astra",
      approvalMode: "ask" as const,
    }
    const next = chooseModel(pending, selection)
    expect(next.conversations[0]?.turns).toHaveLength(1)
    expect(next.conversations).toHaveLength(1)
    expect(next.conversations[0]?.selection).toBeUndefined()
    expect(next.conversations[0]?.stagedModel).toEqual({
      agent: "codex",
      modelId: "gpt-6-astra",
    })
  })

  it("never empties the tabs", () => {
    const only = closeConversation(emptyLocalTabs(), "c0")
    expect(only.conversations).toHaveLength(1)
    expect(only.conversations[0]!.id).toBe("c1")
    expect(only.activeId).toBe("c1")
  })

  it("no-ops an unknown id", () => {
    const tabs = emptyLocalTabs()
    const next = closeConversation(tabs, "missing")
    expect(next.conversations).toBe(tabs.conversations)
    expect(next.activeId).toBe("c0")
  })
})

describe("setActive / setDraft", () => {
  it("switches tabs and writes a draft on the open conversation", () => {
    const two = openConversation(emptyLocalTabs())
    const drafted = setDraft(two, { draft: textContent("note"), id: "c0" })
    expect(setActive(drafted, "c0").activeId).toBe("c0")
    expect(drafted.conversations[0]!.draft).toEqual(textContent("note"))
    expect(setActive(two, "missing")).toBe(two)
  })
})

describe("openListed", () => {
  const listed = {
    serverConversationId: "0b8f1c2e-1111-4a4a-8b8b-000000000001",
    title: "Flights to Lisbon",
  }

  it("reopens a listed conversation as a ready tab named by the list", () => {
    const opened = openListed(emptyLocalTabs(), listed)
    const tab = opened.conversations.find((item) => item.id === opened.activeId)!
    expect(opened.conversations).toHaveLength(2)
    expect(tab).toMatchObject({
      title: "Flights to Lisbon",
      serverConversationId: listed.serverConversationId,
      serverReady: true,
      turns: [],
    })
    expect(tab.titleEdited).toBeUndefined()
  })

  it("shows the tab that already holds it rather than opening a second", () => {
    const once = openListed(emptyLocalTabs(), listed)
    const elsewhere = setActive(once, "c0")
    const twice = openListed(elsewhere, { ...listed, title: null })
    expect(twice.conversations).toHaveLength(2)
    expect(twice.activeId).toBe(once.activeId)
  })

  it("names a conversation the gateway has no title for as its list row does", () => {
    const opened = openListed(emptyLocalTabs(), { ...listed, title: null })
    expect(opened.conversations.at(-1)!.title).toBe(UNTITLED)
  })

  it("opened without showing it, adds the tab and leaves the one in front", () => {
    const start = emptyLocalTabs()
    const asked = openListed(start, listed, { activate: false })
    expect(asked.activeId).toBe(start.activeId)
    expect(asked.conversations.at(-1)).toMatchObject({
      serverConversationId: listed.serverConversationId,
      serverReady: true,
    })
    expect(openListed(asked, listed, { activate: false })).toBe(asked)
  })
})
