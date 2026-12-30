// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeAll, beforeEach, expect, it, vi } from "vitest"

import { createDependencies } from "../../composition/dependencies"
import { SubmissionRefusedError, useConversation } from "../../conversation/testing"
import { scenarioEffects, type ConversationEffects } from "../../conversation/testing"
import {
  contentText,
  openConversation,
  sendDraft,
  setDraft,
} from "../../conversation/testing"
import { sessionReady } from "../../session/adapters/store/slice"
import { makeStore } from "../../store"
import { useAttachmentUploads } from "../ui/use-attachment-uploads"
import { askChat } from "./ask-chat"

const DIGEST = `sha256:${"ab".repeat(32)}`
const picture = () => new File(["jpeg"], "Screenshot.jpg", { type: "image/jpeg" })

let root: Root
beforeAll(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: false })
  Object.assign(URL, { createObjectURL: () => "blob:x", revokeObjectURL: () => {} })
})
beforeEach(() => {
  localStorage.clear()
  root = createRoot(document.createElement("div"))
})
afterEach(() => root.unmount())

function bench(change: (effects: ConversationEffects) => Partial<ConversationEffects>) {
  const effects = scenarioEffects("echo")
  const dependencies = createDependencies({
    conversation: { ...effects, ...change(effects) },
  })
  const store = makeStore(dependencies)
  store.dispatch(sessionReady({ hello: {}, health: {} } as never))
  function Panel() {
    useAttachmentUploads(useConversation(), dependencies.attachments, async () => DIGEST)
    return null
  }
  root.render(
    React.createElement(Provider, { store, children: React.createElement(Panel) }),
  )
  const opened = (isPanelOpen = false) => {
    const send = askChat({
      store,
      resources: dependencies.attachments,
      storage: localStorage,
      digest: async () => DIGEST,
      timers: { setTimeout, clearTimeout: (timer) => clearTimeout(timer as never) },
    })
    return (words: string, seen: File | null, handedOver = async () => {}) =>
      send({ id: 1, words, seen: seen !== null, isPanelOpen }, seen, handedOver)
  }
  const chats = () => store.getState().conversation.conversations
  const active = () =>
    chats().find((chat) => chat.id === store.getState().conversation.activeId)!
  const said = () =>
    active().turns.flatMap((turn) =>
      turn.from === "user" ? [contentText(turn.content)] : [],
    )
  return { store, opened, chats, active, said }
}

it("HOLDASK-004 sends every ask to one chat, with its picture, also after a restart", async () => {
  const { opened, active, chats, said } = bench(() => ({}))
  const send = opened()
  expect(await send("one", picture())).toBe(true)
  const first = active().serverConversationId
  expect(first).toBeDefined()
  expect(await send("two", null)).toBe(true)
  expect(await opened()("three", picture())).toBe(true)
  expect(active().serverConversationId).toBe(first)
  expect(chats()).toHaveLength(1)
  expect(said()).toEqual(["one", "two", "three"])
  const images = active().turns.map((turn) =>
    turn.from === "user" ? turn.content.filter((part) => part.type !== "text").length : 0,
  )
  expect(images.filter(Boolean)).toEqual([1, 1])
  expect(active().draft).toEqual([])
})

it("HOLDASK-003 leaves what the person was writing in that chat alone", async () => {
  const { store, opened, active, said } = bench(() => ({}))
  const send = opened()
  await send("one", null)
  store.dispatch(setDraft({ draft: [{ type: "text", text: "half a thought" }] }))
  expect(await send("two", picture())).toBe(true)
  expect(said()).toEqual(["one", "two"])
  expect(active().draft).toEqual([{ type: "text", text: "half a thought" }])
})

it("HOLDASK-004 starts a new chat when that chat was deleted", async () => {
  const deleted = new Set<string>()
  const { opened, active, said } = bench((effects) => ({
    create: async (id, selection) => {
      if (deleted.has(id)) throw new SubmissionRefusedError("conversation-deleted")
      return effects.create(id, selection)
    },
  }))
  const send = opened()
  await send("one", null)
  const first = active().serverConversationId!
  deleted.add(first)
  expect(await send("two", picture())).toBe(true)
  expect(active().serverConversationId).not.toBe(first)
  expect(said()).toEqual(["two"])
  deleted.add(active().serverConversationId!)
  expect(await send("three", null)).toBe(true)
  expect(said()).toEqual(["three"])
})

it("HOLDASK-005 keeps the words and the picture in the message when it can't be sent", async () => {
  const { opened, active } = bench(() => ({
    stageAttachment: async () => {
      throw new Error("no room")
    },
  }))
  expect(await opened()("look at this", picture())).toBe(false)
  expect(contentText(active().draft)).toBe("look at this")
  expect(active().draft.filter((part) => part.type === "file")).toHaveLength(1)
})

it("HOLDASK-003 leaves the chat on screen alone while the panel is open", async () => {
  const { store, opened, active, chats } = bench(() => ({}))
  store.dispatch(openConversation())
  store.dispatch(setDraft({ draft: [{ type: "text", text: "elsewhere" }] }))
  const here = active().id
  expect(await opened(true)("one", picture())).toBe(true)
  expect(active().id).toBe(here)
  expect(active().draft).toEqual([{ type: "text", text: "elsewhere" }])
  expect(chats().filter((chat) => chat.turns.length > 0)).toHaveLength(1)
})

it("HOLDASK-005 sends the words alone to a model that takes no pictures", async () => {
  const { opened, active, said } = bench((effects) => ({
    follow: (id, follower) =>
      effects.follow(id, {
        ...follower,
        view: (view) =>
          follower.view({
            ...view,
            capabilities: { ...view.capabilities, imageInput: false },
          }),
      }),
  }))
  expect(await opened()("one", picture())).toBe(true)
  expect(said()).toEqual(["one"])
  expect(active().draft).toEqual([])
})

it("HOLDASK-005 keeps one copy when the gateway refuses the message", async () => {
  const { opened, active, said } = bench(() => ({
    submit: async () => {
      throw new SubmissionRefusedError("conversation-capacity")
    },
  }))
  for (const seen of [picture(), null]) {
    localStorage.clear()
    const steps: string[] = []
    const send = opened()
    expect(await send("look", seen, async () => void steps.push("taken"))).toBe(false)
    expect(contentText(active().draft)).toBe("look")
    expect(active().draft.filter((part) => part.type === "file")).toHaveLength(
      seen ? 1 : 0,
    )
    expect(said().length).toBeLessThanOrEqual(1)
    expect(steps).toContain("taken")
  }
})

it("HOLDASK-005 hands an ask over only when it is about to be sent", async () => {
  const steps: string[] = []
  const { opened } = bench((effects) => ({
    stageAttachment: async (...given) => {
      steps.push("stored")
      return effects.stageAttachment(...given)
    },
    submit: async (prepared) => {
      steps.push("submitted")
      return effects.submit(prepared)
    },
  }))
  await opened()("one", picture(), async () => {
    expect(localStorage.length).toBe(1)
    steps.push("taken")
  })
  expect(steps).toEqual(["stored", "taken", "submitted"])
})

it("HOLDASK-005 takes back only its own message when another one fails beside it", async () => {
  let isDown = false
  const waiting: (() => void)[] = []
  const { store, opened, active, said } = bench((effects) => ({
    submit: async (prepared) => {
      if (!isDown) return effects.submit(prepared)
      await new Promise<void>((resolve) => void waiting.push(resolve))
      if (prepared.text === "ask") throw new Error("the line dropped")
      throw new SubmissionRefusedError("conversation-capacity")
    },
  }))
  const send = opened()
  await send("one", null)
  isDown = true
  const ask = send("ask", null)
  await vi.waitFor(() => expect(waiting).toHaveLength(1))
  const typed = store.dispatch(sendDraft({ content: [{ type: "text", text: "typed" }] }))
  await vi.waitFor(() => expect(waiting).toHaveLength(2))
  store.dispatch(setDraft({ draft: [{ type: "text", text: "half a thought" }] }))
  for (const fail of waiting) fail()
  expect(await ask).toBe(false)
  await typed
  expect(said()).toEqual(["one", "ask", "typed"])
  expect(active().draft).toEqual([{ type: "text", text: "half a thought" }])
})
