// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeAll, beforeEach, expect, it, vi } from "vitest"

import { createDependencies } from "../../composition/dependencies"
import { SubmissionRefusedError, useConversation } from "../../conversation/testing"
import { scenarioEffects, type ConversationEffects } from "../../conversation/testing"
import {
  attachFiles,
  closeTab,
  contentText,
  MAX_DRAFT_ATTACHMENTS,
  openConversation,
  sendDraft,
  setDraft,
} from "../../conversation/testing"
import { sessionReady } from "../../session/adapters/store/slice"
import { makeStore } from "../../store"
import { useAttachmentUploads } from "../ui/use-attachment-uploads"
import type { Ask } from "../application/send-asks"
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
  const did: string[] = []
  const opened = (
    isPanelOpen: () => boolean = () => false,
    storage: Pick<Storage, "getItem" | "setItem"> = localStorage,
  ) => {
    const send = askChat({
      store,
      resources: dependencies.attachments,
      storage,
      digest: async () => DIGEST,
      isPanelOpen: async () => isPanelOpen(),
      place: {
        begin: async (ask, turn, { app, near, isPictured }) => {
          did.push(
            `begin ${ask} ${turn} ${app} ${near.x}${isPictured ? " pictured" : ""}`,
          )
          return { missed: ["dance"] }
        },
        over: async (turn) => void did.push(`over ${turn}`),
      },
      timers: { setTimeout, clearTimeout: (timer) => clearTimeout(timer as never) },
    })
    return (
      words: string,
      seen: File | null,
      handedOver = async () => {},
      screen: Ask["screen"] = null,
    ) =>
      send(
        { id: 1, words, seen: seen !== null, near: { x: 1, y: 2 }, screen },
        seen,
        handedOver,
      )
  }
  const chats = () => store.getState().conversation.conversations
  const active = () =>
    chats().find((chat) => chat.id === store.getState().conversation.activeId)!
  const said = () =>
    active().turns.flatMap((turn) =>
      turn.from === "user" ? [contentText(turn.content)] : [],
    )
  const fill = (count: number) =>
    store.dispatch(
      attachFiles({
        files: Array.from({ length: count }, picture).flatMap((file) =>
          dependencies.attachments.add([file]),
        ),
        conversationId: active().id,
      }),
    )
  return { did, store, opened, chats, active, said, fill }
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
  expect(await opened(() => true)("one", picture())).toBe(true)
  expect(active().id).toBe(here)
  expect(active().draft).toEqual([{ type: "text", text: "elsewhere" }])
  expect(chats().filter((chat) => chat.turns.length > 0)).toHaveLength(1)
})

it("HOLDASK-003 leaves the chat a person opened while the ask was on its way alone", async () => {
  let isOpen = false
  let here = ""
  const { store, opened, active, chats } = bench((effects) => ({
    create: async (...asked) => {
      const made = await effects.create(...asked)
      if (!isOpen) {
        isOpen = true
        store.dispatch(openConversation())
        store.dispatch(setDraft({ draft: [{ type: "text", text: "elsewhere" }] }))
        here = active().id
      }
      return made
    },
  }))
  expect(await opened(() => isOpen)("one", null)).toBe(true)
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

it("HOLDASK-005 keeps a refused ask when its tab was closed, and sends no maybe-sent one twice", async () => {
  for (const isKnown of [true, false]) {
    localStorage.clear()
    const waiting: (() => void)[] = []
    const { store, opened, active, chats } = bench(() => ({
      submit: async () => {
        await new Promise<void>((resolve) => void waiting.push(resolve))
        throw isKnown
          ? new SubmissionRefusedError("conversation-capacity")
          : new Error("the line dropped")
      },
    }))
    const ask = opened()("look", picture())
    await vi.waitFor(() => expect(active().turns).toHaveLength(1))
    const { id, serverConversationId } = active()
    await vi.waitFor(() => expect(waiting).toHaveLength(1))
    void store.dispatch(closeTab(id))
    expect(chats().some((chat) => chat.id === id)).toBe(false)
    waiting[0]!()
    expect(await ask).toBe(false)
    expect(active().serverConversationId).toBe(serverConversationId)
    expect(contentText(active().draft)).toBe(isKnown ? "look" : "")
    expect(active().draft.filter((part) => part.type === "file")).toHaveLength(
      isKnown ? 1 : 0,
    )
  }
})

it("HOLDASK-005 says so when the message has no room for the picture", async () => {
  const { opened, active, fill } = bench(() => ({
    submit: async () => {
      throw new SubmissionRefusedError("conversation-capacity")
    },
  }))
  const send = opened()
  await send("one", null)
  fill(MAX_DRAFT_ATTACHMENTS)
  expect(await send("two", picture())).toBe(false)
  expect(contentText(active().draft)).toBe("one\n\ntwo")
  expect(active().error).toContain("picture of your screen was left out")
})

it("HOLDASK-004 goes on in one chat when it can't be remembered", async () => {
  const { opened, chats, said } = bench(() => ({}))
  const send = opened(() => false, {
    getItem: () => null,
    setItem: () => {
      throw new DOMException("full", "QuotaExceededError")
    },
  })
  expect(await send("one", picture())).toBe(true)
  expect(await send("two", null)).toBe(true)
  expect(chats()).toHaveLength(1)
  expect(said()).toEqual(["one", "two"])
})

it("HOLDASK-005 puts the words after pasted text as a paragraph of their own", async () => {
  const { store, opened, active } = bench(() => ({
    submit: async () => {
      throw new SubmissionRefusedError("conversation-capacity")
    },
  }))
  const send = opened()
  await send("one", null)
  store.dispatch(setDraft({ draft: [{ type: "pasted-text", id: "p", text: "first" }] }))
  await send("second", null)
  expect(contentText(active().draft)).toBe("first\n\nsecond")
})

it("HOLDASK-003 sends the first ask when the chat is still being read by its tab", async () => {
  const { opened, active, said } = bench((effects) => ({
    follow: (id, follower) => {
      let stop = () => {}
      const timer = setTimeout(() => (stop = effects.follow(id, follower)), 30)
      return () => {
        clearTimeout(timer)
        stop()
      }
    },
  }))
  await vi.waitFor(() => expect(active()).toBeDefined())
  expect(await opened()("one", picture())).toBe(true)
  expect(said()).toEqual(["one"])
  expect(active().draft).toEqual([])
})

it("[ONSCREEN-008|test|offered-with-the-message] keeps the field for the message's own turn, before it is sent", async () => {
  const sent: (string | undefined)[] = []
  const { did, opened } = bench((effects) => ({
    submit: (prepared) => {
      sent.push(...did, prepared.turnId, prepared.screen?.app)
      return effects.submit(prepared)
    },
  }))
  const place = { app: "Mail" }
  expect(await opened()("fix this", null, async () => {}, place)).toBe(true)
  const turn = sent[1]
  expect(sent).toEqual([`begin 1 ${turn} Mail 1`, turn, "Mail"])
  expect(did).toEqual([`begin 1 ${turn} Mail 1`])
})

it("[ONSCREEN-040|test|missed-with-an-ask] tells with an ask what its chat last wrote for the screen in vain", async () => {
  const sent: unknown[] = []
  const { opened } = bench((effects) => ({
    submit: (prepared) => {
      sent.push(prepared.screen)
      return effects.submit(prepared)
    },
  }))
  await opened()("fix this", null, async () => {}, { app: "Mail" })
  expect(sent).toEqual([{ app: "Mail", reach: "all", missed: ["dance"] }])
})

it("[ONSCREEN-033|test|a-hold-with-its-picture] tells whether the message had a picture to point in", async () => {
  const { did, opened } = bench(() => ({}))
  await opened()("what is this", picture(), async () => {}, { app: "Mail" })
  expect(did[0]).toMatch(/^begin 1 .* Mail 1 pictured$/)
})

it("[ONSCREEN-008|test|not-sent-not-kept] lets the field go when the message was not sent", async () => {
  const { did, opened } = bench(() => ({
    submit: async () => {
      throw new SubmissionRefusedError("invalid-request")
    },
  }))
  await opened()("fix this", null, async () => {}, { app: "Mail" })
  expect(did).toHaveLength(2)
  expect(did[1]).toBe(did[0].replace("begin 1", "over").replace(" Mail 1", ""))
})

it("[ONSCREEN-008|test|kept-while-uncertain] keeps the field when whether the message was taken is not known", async () => {
  const { did, opened } = bench(() => ({
    submit: async () => {
      throw new Error("no answer")
    },
  }))
  await opened()("fix this", null, async () => {}, { app: "Mail" })
  expect(did).toHaveLength(1)
})
