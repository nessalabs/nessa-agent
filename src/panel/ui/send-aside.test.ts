// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

vi.mock("../../conversation", () => import("../../conversation/testing"))

import { createDependencies } from "../../composition/dependencies"
import type { MessageContent } from "../../conversation"
import { sessionReady, sessionReconnecting } from "../../session/testing"
import { makeStore } from "../../store"
import {
  AttachmentResource,
  attachFiles,
  scenarioEffects,
  uploadChanged,
  useConversation,
  type ConversationEffects,
} from "../../conversation/testing"

const textContent = (text: string): MessageContent => [{ type: "text", text }]

let root: Root
let container: HTMLDivElement
let chat: ReturnType<typeof useConversation>

function Surface() {
  chat = useConversation()
  return null
}

async function open(effects: ConversationEffects) {
  const store = makeStore(createDependencies({ conversation: effects }))
  store.dispatch(ready())
  await React.act(async () =>
    root.render(
      React.createElement(
        React.StrictMode,
        null,
        React.createElement(Provider, { store, children: React.createElement(Surface) }),
      ),
    ),
  )
  return { store, tabs: () => store.getState().conversation }
}

const picture = AttachmentResource.create({
  name: "screen.png",
  mimeType: "image/png",
  size: 1,
  previewUrl: "blob:screen",
  path: null,
})

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})
afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})

it("[PANELSEND-002|test|moves-the-prompt] sends once, behind the chat on screen", async () => {
  const effects = scenarioEffects("echo")
  const submit = vi.fn(effects.submit)
  const { tabs } = await open({ ...effects, submit })
  await React.act(async () => {
    expect(chat.sendAside(textContent("later"))).toBe(true)
  })
  await vi.waitFor(() => expect(submit).toHaveBeenCalledTimes(1))
  expect(tabs().activeId).toBe("c0")
  expect(tabs().conversations[0]?.turns).toEqual([])
  expect(tabs().conversations[1]?.turns[0]).toMatchObject({
    from: "user",
    content: textContent("later"),
  })
})

it("[PANELSEND-004|test|follows-while-it-works] follows a chat behind until it is done", async () => {
  const effects = scenarioEffects("echo")
  const { tabs } = await open(effects)
  await React.act(async () => {
    chat.sendAside(textContent("later"))
  })
  await React.act(async () => {
    await vi.waitFor(() => {
      expect(tabs().conversations[1]?.turns.at(-1)?.from).toBe("assistant")
      expect(tabs().conversations[1]?.phase).toBe("idle")
    })
  })
})

it("[PANELSEND-003|test|failed-image-keeps-the-prompt] keeps a prompt whose image failed", async () => {
  const effects = scenarioEffects("echo")
  const submit = vi.fn(effects.submit)
  const { store, tabs } = await open({ ...effects, submit })
  await React.act(async () => {
    store.dispatch(attachFiles({ files: [picture], conversationId: "c0" }))
  })
  await React.act(async () => {
    expect(chat.sendAside(textContent("look"))).toBe(true)
  })
  const beside = tabs().conversations[1]
  const file = beside?.draft.find((part) => part.type === "file")
  if (!beside || file?.type !== "file") throw new Error("the picture did not move")
  const target = { conversationId: beside.id, placementId: file.placementId }
  await React.act(async () => {
    store.dispatch(uploadChanged({ ...target, to: "uploading" }))
  })
  expect(tabs().conversations[1]?.sendsWhenReady).toBe(true)
  await React.act(async () => {
    store.dispatch(uploadChanged({ ...target, to: "failed", reason: "unavailable" }))
  })
  expect(submit).not.toHaveBeenCalled()
  expect(tabs().conversations[1]).toMatchObject({
    sendsWhenReady: undefined,
    error: expect.stringMatching(/did not upload/),
  })
  expect(tabs().conversations[1]?.draft).toHaveLength(2)
})

async function pictureAside(effects: ConversationEffects) {
  const { store, tabs } = await open(effects)
  await React.act(async () => {
    store.dispatch(attachFiles({ files: [picture], conversationId: "c0" }))
  })
  await React.act(async () => {
    expect(chat.sendAside(textContent("look"))).toBe(true)
  })
  const beside = tabs().conversations[1]
  const file = beside?.draft.find((part) => part.type === "file")
  if (!beside || file?.type !== "file") throw new Error("the picture did not move")
  const { placementId } = file
  const upload = async () => {
    await React.act(async () => {
      store.dispatch(
        uploadChanged({ conversationId: beside.id, placementId, to: "uploading" }),
      )
      await chat.stageAttachment(
        {
          conversationId: beside.id,
          placementId,
          file: {
            mediaType: "image/png",
            size: 1,
            digest: `sha256:${"a".repeat(64)}`,
          },
          bytes: new Blob(["x"]),
        },
        new AbortController().signal,
      )
    })
  }
  return { store, tabs, id: beside.id, upload }
}

const ready = () =>
  sessionReady({ hello: {}, health: {} } as Parameters<typeof sessionReady>[0])

it("[PANELSEND-003|test|waits-for-its-images] sends once when its image is stored", async () => {
  const effects = scenarioEffects("echo")
  const submit = vi.fn(effects.submit)
  const { tabs, upload } = await pictureAside({ ...effects, submit })
  expect(submit).not.toHaveBeenCalled()
  await upload()
  await vi.waitFor(() => expect(submit).toHaveBeenCalledTimes(1))
  await React.act(async () => {
    await vi.waitFor(() => expect(tabs().conversations[1]?.phase).toBe("idle"))
  })
  expect(submit).toHaveBeenCalledTimes(1)
  expect(tabs().activeId).toBe("c0")
  expect(tabs().conversations[1]).toMatchObject({ draft: [], error: undefined })
})

it("[PANELSEND-003|test|gateway-away-while-it-waits] sends once the gateway is back", async () => {
  const effects = scenarioEffects("echo")
  const submit = vi.fn(effects.submit)
  const { store, tabs, upload } = await pictureAside({ ...effects, submit })
  await React.act(async () => {
    store.dispatch(sessionReconnecting())
  })
  await upload()
  expect(submit).not.toHaveBeenCalled()
  expect(tabs().conversations[1]?.sendsWhenReady).toBe(true)
  await React.act(async () => {
    store.dispatch(ready())
  })
  await vi.waitFor(() => expect(submit).toHaveBeenCalledTimes(1))
})

it("[PANELSEND-003|test|closed-while-it-waits] sends nothing from a closed tab", async () => {
  const effects = scenarioEffects("echo")
  const submit = vi.fn(effects.submit)
  const { tabs, id, upload } = await pictureAside({ ...effects, submit })
  await React.act(async () => chat.closeConversation(id))
  await upload()
  expect(tabs().conversations).toHaveLength(1)
  expect(submit).not.toHaveBeenCalled()
})

it("[PANELSEND-003|test|return-while-it-waits] Return there answers that images are uploading", async () => {
  const effects = scenarioEffects("echo")
  const submit = vi.fn(effects.submit)
  const { tabs, id, upload } = await pictureAside({ ...effects, submit })
  await React.act(async () => chat.setActive(id))
  await React.act(async () => {
    expect(await chat.submit(textContent("look"))).toBe(false)
  })
  expect(tabs().conversations[1]?.error).toMatch(/still uploading/)
  await upload()
  await vi.waitFor(() => expect(submit).toHaveBeenCalledTimes(1))
})

it("[PANELSEND-003|test|refused-prompt-stays] keeps the prompt here with no gateway", async () => {
  const store = makeStore(createDependencies({ conversation: scenarioEffects("echo") }))
  await React.act(async () =>
    root.render(
      React.createElement(Provider, { store, children: React.createElement(Surface) }),
    ),
  )
  await React.act(async () => chat.setDraft(textContent("later")))
  await React.act(async () => {
    expect(chat.sendAside(textContent("later"))).toBe(false)
  })
  const { conversations } = store.getState().conversation
  expect(conversations).toHaveLength(1)
  expect(conversations[0]).toMatchObject({
    draft: textContent("later"),
    error: expect.stringMatching(/Not connected/),
  })
})
