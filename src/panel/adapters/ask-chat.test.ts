// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeAll, beforeEach, expect, it } from "vitest"

import { createDependencies } from "../../composition/dependencies"
import { SubmissionRefusedError, useConversation } from "../../conversation/testing"
import { scenarioEffects, type ConversationEffects } from "../../conversation/testing"
import { setDraft } from "../../conversation/testing"
import { contentText } from "../../conversation/model"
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
  const opened = () =>
    askChat({
      store,
      resources: dependencies.attachments,
      storage: localStorage,
      timers: { setTimeout, clearTimeout: (timer) => clearTimeout(timer as never) },
    })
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
