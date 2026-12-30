// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { beforeEach, expect, it, vi } from "vitest"
import { HeldFilesProvider } from "../../../../conversation"
import { transcriptFrom } from "../../adapters/gateway/gateway-views"
import { view } from "../../adapters/gateway/fake-gateway"
import { fakeSource, outboxOf, ready, shown, testStore } from "../../testing"
import {
  addComposerImages,
  newSession,
  sendMessage,
  setComposerText,
} from "../../adapters/store/commands"
import { Message } from "./message"

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
})

it("shows retained input metadata, reading back only the image the conversation holds", async () => {
  const read = vi.fn(() => new Promise<Blob>(() => {}))
  const save = vi.fn(async () => "cancelled" as const)
  const transcript = transcriptFrom(
    view("original", {
      messages: [
        {
          turn: 0,
          turnId: "e1",
          userText: "Inspect `this` [report].",
          attachments: [{ digest: "a".repeat(64), mediaType: "image/png", size: 2048 }],
          files: [{ path: "/workspace/quarterly [report].csv" }],
          status: "completed",
          parts: [],
        },
      ],
    }),
    1,
    () => 1,
    1000,
  )
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  try {
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <HeldFilesProvider read={read} save={save}>
            <Message
              sessionId="original"
              message={transcript.messages[0]}
              isNew={false}
            />
          </HeldFilesProvider>
        </Provider>,
      ),
    )
    expect(host.querySelector('ul[aria-label="2 attachments"]')).not.toBeNull()
    expect([...host.querySelectorAll("li")].map((tile) => tile.title)).toEqual([
      "PNG image, 2 KiB",
      "/workspace/quarterly [report].csv",
    ])
    expect(host.textContent).toContain("Inspect this [report].")
    expect(host.querySelector("img, button")).toBeNull()
    expect(read).toHaveBeenCalledTimes(1)
    expect(read.mock.calls[0]).toEqual([
      "original",
      { digest: "a".repeat(64), mediaType: "image/png", size: 2048 },
      expect.anything(),
    ])
    expect(save).not.toHaveBeenCalled()
  } finally {
    await act(async () => root.unmount())
    host.remove()
  }
})

it("[CHATIMG-002|test|held-image-opens] opens a held image in the window's image view", async () => {
  URL.createObjectURL = (() => "blob:held/1") as typeof URL.createObjectURL
  URL.revokeObjectURL = (() => {}) as typeof URL.revokeObjectURL
  const read = vi.fn(async () => new Blob(["png"]))
  const save = vi.fn(async () => "cancelled" as const)
  const image = { digest: "a".repeat(64), mediaType: "image/png" as const, size: 3 }
  const transcript = transcriptFrom(
    view("original", {
      messages: [
        {
          turn: 0,
          turnId: "e1",
          userText: "Look",
          attachments: [image],
          files: [],
          status: "completed",
          parts: [],
        },
      ],
    }),
    1,
    () => 1,
    1000,
  )
  const store = testStore()
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  try {
    await act(async () =>
      root.render(
        <Provider store={store}>
          <HeldFilesProvider read={read} save={save}>
            <Message
              sessionId="original"
              message={transcript.messages[0]}
              isNew={false}
            />
          </HeldFilesProvider>
        </Provider>,
      ),
    )
    await act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
    const tile = host.querySelector<HTMLButtonElement>(
      'button[aria-label="Open PNG image, 3 B"]',
    )
    expect(tile).not.toBeNull()
    await act(async () => tile?.click())
    expect(store.getState().workspace.chatDetails.view).toMatchObject({
      kind: "image",
      sessionId: "original",
      image: { kind: "held", name: "PNG image, 3 B", fileName: "image.png", image },
    })
  } finally {
    await act(async () => root.unmount())
    host.remove()
  }
})

it("[CHATIMG-002|test|pasted-image-opens] opens a pasted image the window still holds by its URL", async () => {
  const source = fakeSource()
  const { store } = await ready(source)
  store.dispatch(newSession())
  const [sessionId] = shown(store)
  const png = new File([new Uint8Array([1])], "shot.png", { type: "image/png" })
  store.dispatch(addComposerImages({ sessionId, files: [png] }))
  const [image] = store.getState().workspace.composerImages[sessionId]
  store.dispatch(setComposerText({ sessionId, text: "Look" }))
  source.refuse("send", "unavailable")
  await store.dispatch(
    sendMessage({
      initiator: "person",
      sessionId,
      selection: {
        draft: store.getState().workspace.composerText[sessionId],
        imageIds: [image.id],
      },
    }),
  )
  const [sent] = outboxOf(store, sessionId)
  expect(sent.localImages).toEqual([image])
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  try {
    await act(async () =>
      root.render(
        <Provider store={store}>
          <HeldFilesProvider read={vi.fn()} save={vi.fn()}>
            <Message sessionId={sessionId} message={sent} isNew={false} />
          </HeldFilesProvider>
        </Provider>,
      ),
    )
    const tile = host.querySelector<HTMLButtonElement>(
      'button[aria-label="Open shot.png"]',
    )
    expect(tile).not.toBeNull()
    await act(async () => tile?.click())
    expect(store.getState().workspace.chatDetails.view).toMatchObject({
      kind: "image",
      image: { kind: "url", name: "shot.png", url: image.url },
    })
  } finally {
    await act(async () => root.unmount())
    host.remove()
  }
})

it("[CHATVIDEO-008|test|a-longer-answer-keeps-its-player] a video keeps its player while the agent adds to the same answer", async () => {
  URL.createObjectURL = (() => "blob:held/1") as typeof URL.createObjectURL
  URL.revokeObjectURL = (() => {}) as typeof URL.revokeObjectURL
  const film = {
    kind: "file" as const,
    artifactId: "a1",
    version: 1,
    name: "walkthrough.mp4",
    digest: `sha256:${"a".repeat(64)}`,
    mediaType: "video/mp4",
    size: 4,
  }
  const read = async () => new Blob(["film"])
  const save = async () => "cancelled" as const
  const store = testStore()
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  const answer = (texts: readonly string[]) =>
    act(async () => {
      root.render(
        <Provider store={store}>
          <HeldFilesProvider read={read} save={save}>
            <Message
              sessionId="original"
              message={{
                id: "r1",
                role: "agent",
                at: 1,
                turn: 0,
                working: true,
                parts: [...texts.map((text) => ({ kind: "text" as const, text })), film],
              }}
              isNew={false}
            />
          </HeldFilesProvider>
        </Provider>,
      )
      await new Promise((resolve) => setTimeout(resolve, 0))
    })
  try {
    await answer(["Made a video."])
    const player = host.querySelector("video")
    expect(player).not.toBeNull()
    await answer(["Made a video.", "Here is what the change does."])
    expect(host.textContent).toContain("Here is what the change does.")
    expect(host.querySelector("video")).toBe(player)
  } finally {
    await act(async () => root.unmount())
    host.remove()
  }
})
