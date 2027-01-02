import { describe, expect, it, vi } from "vitest"

import { MAX_MESSAGE_TEXT_BYTES } from "@nessa/client/internal"
import { QUOTED_SELECTION_LIMITS } from "../../../../conversation"
import { emptyTranscript } from "../../model/transcript"
import { makeDesktopStore, type DesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import type { ComposerSelection } from "../../application/workspace-state"

import {
  astra,
  fakeSource,
  keptFilter,
  outboxOf,
  ready,
  roomyGrid,
  settle,
  shown,
  summary,
  testIndex,
  silentChatActs,
} from "../../testing"

import {
  DRAFT_IMAGE_LIMITS,
  addComposerElement,
  addComposerImages,
  approve,
  archiveSession,
  chooseModel,
  closeView,
  deny,
  discardUnsent,
  followWorkspace,
  loadWorkspace,
  newSession,
  openBeside,
  openSession,
  openView,
  pinSession,
  removeComposerImage,
  removeComposerQuote,
  resendMessage,
  retryOpening,
  sendMessage,
  sendOrKeep,
  setComposerText,
} from "./commands"
import { workspaceActions } from "./slice"

function retryRefusedOpening(store: DesktopStore, sessionId: string) {
  return retryOpening({
    sessionId,
    retry: async (messageId) => {
      await store.dispatch(resendMessage({ sessionId, messageId, initiator: "person" }))
    },
  })
}

describe("sending", () => {
  it.each(["an open chat", "a new chat"])(
    "[SENDFAIL-003|unit|too-long-kept] keeps a message too long to send in the composer of %s",
    async (where) => {
      const { store, source } = await ready()
      if (where === "a new chat") store.dispatch(newSession())
      const [sessionId] = shown(store)
      const send = (text: string) => {
        store.dispatch(setComposerText({ sessionId, text }))
        const draft = store.getState().workspace.composerText[sessionId]
        return store.dispatch(
          sendMessage({ initiator: "person", sessionId, selection: { draft } }),
        )
      }
      const most = "é".repeat(MAX_MESSAGE_TEXT_BYTES / 2)
      expect(await send("a\n".repeat(MAX_MESSAGE_TEXT_BYTES / 2))).toBe("too-long")
      expect(await send(`${most}x`)).toBe("too-long")
      expect(store.getState().workspace.composerText[sessionId]?.text).toBe(`${most}x`)
      expect(store.getState().workspace.outbox[sessionId]).toBeUndefined()
      expect(store.getState().workspace.drafts[sessionId] !== undefined).toBe(
        where === "a new chat",
      )
      expect(source.calls.some((call) => call[0] === "send")).toBe(false)
      expect(await send(most)).toBe("sent")
      expect(store.getState().workspace.composerText[sessionId]).toBeUndefined()
    },
  )

  it("[SENDFAIL-003|unit|too-long-kept] puts what a new chat was asked back in its composer", async () => {
    const { store } = await ready()
    store.dispatch(newSession())
    const [sessionId] = shown(store)
    const text = "x".repeat(MAX_MESSAGE_TEXT_BYTES + 1)
    store.dispatch(sendOrKeep(sessionId, text))
    await settle()
    expect(store.getState().workspace.composerText[sessionId]?.text).toBe(text)
    expect(store.getState().workspace.outbox[sessionId]).toBeUndefined()
  })

  it("holds the room quotes are given to the bound on a message", () => {
    expect(QUOTED_SELECTION_LIMITS.messageBytes).toBe(MAX_MESSAGE_TEXT_BYTES)
  })

  it("[SENDFAIL-003|unit|too-long-kept] leaves nothing too long to be sent again", async () => {
    const { store, source } = await ready()
    const [sessionId] = shown(store)
    const messageId = "answer"
    expect(
      await store.dispatch(
        sendMessage({
          initiator: "person",
          sessionId,
          messageId,
          text: "x".repeat(MAX_MESSAGE_TEXT_BYTES + 1),
        }),
      ),
    ).toBe("too-long")
    expect(
      await store.dispatch(resendMessage({ initiator: "person", sessionId, messageId })),
    ).toBe("not-asked")
    expect(source.calls.some((call) => call[0] === "send")).toBe(false)
  })

  it("starts a draft with its first message and asks the source to start it under the same id", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "  Fix the rain.  " }),
    )
    const sent = source.calls.find((call) => call[0] === "send")?.[1]
    expect(sent).toMatchObject({
      sessionId: draftId,
      text: "Fix the rain.",
      start: { channelId: "desktop", title: "Fix the rain" },
    })
    const workspace = store.getState().workspace
    expect(workspace.sessions[draftId].title).toBe("Fix the rain")
    expect(outboxOf(store, draftId)[0].delivery).toBeUndefined()
    expect(
      source.calls.some((call) => call[0] === "transcript" && call[1] === draftId),
    ).toBe(false)
  })

  it("says a message the person spoke was spoken, again when it is sent again", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    source.refuse("send", "not-supported")
    await store.dispatch(
      sendMessage({
        initiator: "person",
        sessionId: draftId,
        text: "Said aloud.",
        spoken: true,
      }),
    )
    const [refused] = outboxOf(store, draftId)
    expect(refused).toMatchObject({ spoken: true, delivery: { state: "failed" } })
    await store.dispatch(
      resendMessage({ initiator: "person", sessionId: draftId, messageId: refused.id }),
    )
    const sends = source.calls.filter((call) => call[0] === "send").map((call) => call[1])
    expect(sends).toHaveLength(2)
    for (const sent of sends)
      expect(sent).toMatchObject({ text: "Said aloud.", spoken: true })
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Typed." }),
    )
    const typed = source.calls.filter((call) => call[0] === "send").at(-1)?.[1]
    expect(typed).not.toHaveProperty("spoken")
  })

  it("opens a refused chat in a new session, then sends its refused message again", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    source.refuse("send", "not-supported", {
      message: "context_not_restored",
      code: "context_not_restored",
    })
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Carry on." }),
    )
    expect(outboxOf(store, draftId)[0].delivery).toMatchObject({ state: "failed" })
    source.refuse("send", undefined)
    expect(await store.dispatch(retryRefusedOpening(store, draftId))).toBe("started")
    const order = source.calls
      .map((call) => call[0])
      .filter((method) => method === "startFresh" || method === "send")
    expect(order).toEqual(["send", "startFresh", "send"])
    expect(outboxOf(store, draftId)[0].delivery?.state).not.toBe("failed")
  })

  it("sends the refused message again as an ordinary send when the new session is refused", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    source.refuse("send", "not-supported", {
      message: "context_not_restored",
      code: "context_not_restored",
    })
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Carry on." }),
    )
    source.refuse("startFresh", "not-supported")
    expect(await store.dispatch(retryRefusedOpening(store, draftId))).toBe("refused")
    expect(source.calls.filter((call) => call[0] === "send")).toHaveLength(2)
    expect(outboxOf(store, draftId)[0].delivery).toMatchObject({ state: "failed" })
  })

  it("takes the images and files put on a composer onto the person's message, which may be attachments alone", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    const png = new File([new Uint8Array([1, 2])], "shot.png", { type: "image/png" })
    const text = new File(["notes"], "notes.txt", { type: "text/plain" })
    expect(
      store.dispatch(addComposerImages({ sessionId: draftId, files: [png, text] })),
    ).toBe(null)
    const [image, file] = store.getState().workspace.composerImages[draftId]
    expect(image).toMatchObject({
      kind: "image",
      name: "shot.png",
      mimeType: "image/png",
      size: 2,
    })
    expect(file).toMatchObject({
      kind: "file",
      name: "notes.txt",
      mimeType: "text/plain",
      size: 5,
    })
    expect(
      store.dispatch(
        addComposerImages({
          sessionId: draftId,
          files: Array(DRAFT_IMAGE_LIMITS.images).fill(png),
        }),
      ),
    ).toBe("too-many")
    const heic = new File([new Uint8Array([1])], "photo.heic", { type: "image/heic" })
    expect(store.dispatch(addComposerImages({ sessionId: draftId, files: [heic] }))).toBe(
      "unsupported",
    )
    expect(store.getState().workspace.composerImages[draftId]).toEqual([image, file])
    await store.dispatch(
      sendMessage({
        initiator: "person",
        sessionId: draftId,
        selection: { draft: undefined, imageIds: [image.id, file.id] },
      }),
    )
    expect(source.calls.find((call) => call[0] === "send")?.[1]).toMatchObject({
      sessionId: draftId,
      text: "",
      images: [image, file],
      start: { title: "2 attachments" },
    })
    expect(store.getState().workspace.composerImages[draftId]).toBeUndefined()
    expect(outboxOf(store, draftId)[0]).toMatchObject({ localImages: [image, file] })
  })

  it("stores a file under the name the upload contract publishes", async () => {
    const { store } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    const text = new File(["x"], "a/b\\c\u0007.txt", { type: "text/plain" })
    expect(store.dispatch(addComposerImages({ sessionId: draftId, files: [text] }))).toBe(
      null,
    )
    expect(store.getState().workspace.composerImages[draftId][0]).toMatchObject({
      kind: "file",
      name: "a_b_c_.txt",
      mimeType: "text/plain",
    })
  })

  it("puts a refused message's images, and its words, back in the composer when it is let go", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    const png = new File([new Uint8Array([1])], "shot.png", { type: "image/png" })
    store.dispatch(addComposerImages({ sessionId: draftId, files: [png] }))
    const [image] = store.getState().workspace.composerImages[draftId]
    store.dispatch(setComposerText({ sessionId: draftId, text: "Look" }))
    source.refuse("send", "not-supported")
    await store.dispatch(
      sendMessage({
        initiator: "person",
        sessionId: draftId,
        selection: {
          draft: store.getState().workspace.composerText[draftId],
          imageIds: [image.id],
        },
      }),
    )
    const refused = outboxOf(store, draftId)[0]
    expect(refused.delivery).toMatchObject({ state: "failed" })
    store.dispatch(discardUnsent({ sessionId: draftId, messageId: refused.id }))
    const workspace = store.getState().workspace
    expect(workspace.composerImages[draftId]).toEqual([image])
    expect(workspace.composerText[draftId]?.text).toBe("Look")
  })

  it("lets a pasted image's bytes go only once nothing names it: not on a refusal, but once the conversation holds the message", async () => {
    const revoke = vi.spyOn(URL, "revokeObjectURL")
    try {
      const { store, source } = await ready()
      store.dispatch(followWorkspace())
      store.dispatch(openSession({ sessionId: "a" }))
      await settle()
      const png = new File([new Uint8Array([1])], "shot.png", { type: "image/png" })
      store.dispatch(addComposerImages({ sessionId: "a", files: [png] }))
      const [image] = store.getState().workspace.composerImages.a
      store.dispatch(setComposerText({ sessionId: "a", text: "See" }))
      source.refuse("send", "unavailable")
      await store.dispatch(
        sendMessage({
          initiator: "person",
          sessionId: "a",
          selection: {
            draft: store.getState().workspace.composerText.a,
            imageIds: [image.id],
          },
        }),
      )
      const [refused] = outboxOf(store, "a")
      store.dispatch(discardUnsent({ sessionId: "a", messageId: refused.id }))
      expect(store.getState().workspace.composerImages.a).toEqual([image])
      expect(revoke).not.toHaveBeenCalled()
      source.refuse("send", undefined)
      await store.dispatch(
        sendMessage({
          initiator: "person",
          sessionId: "a",
          selection: {
            draft: store.getState().workspace.composerText.a,
            imageIds: [image.id],
          },
        }),
      )
      const [sent] = outboxOf(store, "a")
      expect(revoke).not.toHaveBeenCalled()
      const held = {
        ...emptyTranscript("a"),
        revision: 9,
        messages: [{ ...sent, localImages: undefined, delivery: undefined }],
      }
      source.transcripts.set("a", held)
      source.emit({ kind: "transcript", transcript: held })
      await settle()
      expect(outboxOf(store, "a")).toEqual([])
      expect(revoke.mock.calls).toEqual([[image.url]])
    } finally {
      revoke.mockRestore()
    }
  })

  it("[CHATIMG-004|test|pasted-image-survives-hold] keeps a pasted image's bytes while its image view is open, and lets them go when it closes", async () => {
    const revoke = vi.spyOn(URL, "revokeObjectURL")
    try {
      const { store, source } = await ready()
      store.dispatch(followWorkspace())
      store.dispatch(openSession({ sessionId: "a" }))
      await settle()
      const png = new File([new Uint8Array([1])], "shot.png", { type: "image/png" })
      store.dispatch(addComposerImages({ sessionId: "a", files: [png] }))
      const [image] = store.getState().workspace.composerImages.a
      store.dispatch(setComposerText({ sessionId: "a", text: "See" }))
      source.refuse("send", undefined)
      await store.dispatch(
        sendMessage({
          initiator: "person",
          sessionId: "a",
          selection: {
            draft: store.getState().workspace.composerText.a,
            imageIds: [image.id],
          },
        }),
      )
      const [sent] = outboxOf(store, "a")
      store.dispatch(
        openView({
          kind: "image",
          sessionId: "a",
          image: {
            kind: "url",
            name: image.name,
            mimeType: image.mimeType,
            size: image.size,
            url: image.url,
          },
        }),
      )
      expect(store.getState().workspace.chatDetails.view?.kind).toBe("image")
      const held = {
        ...emptyTranscript("a"),
        revision: 9,
        messages: [{ ...sent, localImages: undefined, delivery: undefined }],
      }
      source.transcripts.set("a", held)
      source.emit({ kind: "transcript", transcript: held })
      await settle()
      expect(outboxOf(store, "a")).toEqual([])
      expect(revoke).not.toHaveBeenCalled()
      store.dispatch(closeView())
      expect(revoke.mock.calls).toEqual([[image.url]])
    } finally {
      revoke.mockRestore()
    }
  })

  it("leaves a composer's images for the person when an agent, or a reply sent elsewhere, sends, and takes one off when asked", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    const png = new File([new Uint8Array([1])], "shot.png", { type: "image/png" })
    store.dispatch(addComposerImages({ sessionId: draftId, files: [png, png] }))
    const [first, second] = store.getState().workspace.composerImages[draftId]
    await store.dispatch(
      sendMessage({ initiator: "agent", sessionId: draftId, text: "Go." }),
    )
    expect(source.calls.find((call) => call[0] === "send")?.[1]).not.toHaveProperty(
      "images",
    )
    expect(store.getState().workspace.composerImages[draftId]).toEqual([first, second])
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "And this." }),
    )
    expect(
      source.calls.filter((call) => call[0] === "send").at(-1)?.[1],
    ).not.toHaveProperty("images")
    expect(store.getState().workspace.composerImages[draftId]).toEqual([first, second])
    store.dispatch(removeComposerImage({ sessionId: draftId, imageId: first.id }))
    expect(store.getState().workspace.composerImages[draftId]).toEqual([second])
    store.dispatch(removeComposerImage({ sessionId: draftId, imageId: second.id }))
    expect(store.getState().workspace.composerImages).not.toHaveProperty(draftId)
  })

  it("sends nothing blank, and nothing to a session it does not have", async () => {
    const { store, source } = await ready()
    expect(
      await store.dispatch(
        sendMessage({ initiator: "person", sessionId: "a", text: "   " }),
      ),
    ).toBe("not-asked")
    expect(
      await store.dispatch(
        sendMessage({ initiator: "agent", sessionId: "missing", text: "hi" }),
      ),
    ).toBe("not-asked")
    expect(source.calls.some((call) => call[0] === "send")).toBe(false)
  })

  it("does not send a retained draft after its channel disappears", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    store.dispatch(
      workspaceActions.indexLoaded({
        index: { sections: [], channels: [], sessions: [] },
        draftId: "unused",
        read: "r",
      }),
    )
    expect(store.getState().workspace.drafts[draftId]).toBeDefined()
    expect(
      await store.dispatch(
        sendMessage({ initiator: "person", sessionId: draftId, text: "hi" }),
      ),
    ).toBe("not-asked")
    expect(source.calls.some((call) => call[0] === "send")).toBe(false)
  })

  it("does not deliver a staged first send after a resync removes its channel", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    const sending = store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Keep this" }),
    )
    store.dispatch(
      workspaceActions.indexLoaded({
        index: { sections: [], channels: [], sessions: [] },
        draftId: "unused",
        read: "r",
      }),
    )
    expect(await sending).toBe("not-asked")
    expect(source.calls.some((call) => call[0] === "send")).toBe(false)
    expect(outboxOf(store, draftId)[0].delivery).toMatchObject({
      state: "failed",
      reason: "unavailable",
      diagnostic: { message: "This project is no longer available." },
    })
  })

  it("does not deliver a staged retry after a resync removes its channel", async () => {
    const source = fakeSource()
    source.refuse("send", "unavailable")
    const { store } = await ready(source)
    store.dispatch(newSession())
    const [draftId] = shown(store)
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Keep this" }),
    )
    const messageId = outboxOf(store, draftId)[0].id
    const before = source.calls.filter((call) => call[0] === "send").length
    source.refuse("send", undefined)
    const retrying = store.dispatch(
      resendMessage({ initiator: "person", sessionId: draftId, messageId }),
    )
    store.dispatch(
      workspaceActions.indexLoaded({
        index: { sections: [], channels: [], sessions: [] },
        draftId: "unused",
        read: "r",
      }),
    )
    expect(await retrying).toBe("not-asked")
    expect(source.calls.filter((call) => call[0] === "send")).toHaveLength(before)
    expect(outboxOf(store, draftId)[0].delivery).toMatchObject({
      state: "failed",
      reason: "unavailable",
      diagnostic: { message: "This project is no longer available." },
    })
  })

  it("settles a first send already dispatched when its channel is later removed", async () => {
    const source = fakeSource()
    source.hold("send")
    const { store } = await ready(source)
    store.dispatch(newSession())
    const [draftId] = shown(store)
    const sending = store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Keep this" }),
    )
    await settle()
    expect(source.calls.filter((call) => call[0] === "send")).toHaveLength(1)
    store.dispatch(
      workspaceActions.indexLoaded({
        index: { sections: [], channels: [], sessions: [] },
        draftId: "unused",
        read: "r",
      }),
    )
    await source.release("send")
    expect(await sending).toBe("sent")
    expect(outboxOf(store, draftId)[0].delivery).toBeUndefined()
  })

  it("shows the message as sending until the source takes it", async () => {
    const source = fakeSource()
    const { store } = await ready(source)
    source.hold("send")
    const sending = store.dispatch(
      sendMessage({ initiator: "person", sessionId: "a", text: "hi" }),
    )
    expect(outboxOf(store, "a").at(-1)?.delivery).toMatchObject({ state: "sending" })
    await source.release("send")
    await sending
    expect(outboxOf(store, "a").at(-1)?.delivery).toBeUndefined()
  })

  it("keeps a message sent while the history is still being read", async () => {
    const source = fakeSource()
    source.transcripts.set("c", { ...emptyTranscript("c"), revision: 5 })
    const { store } = await ready(source)
    source.hold("transcript")
    store.dispatch(openSession({ sessionId: "c" }))
    await store.dispatch(sendMessage({ initiator: "person", sessionId: "c", text: "hi" }))
    await source.release("transcript")
    await settle()
    const workspace = store.getState().workspace
    expect(workspace.transcripts.c.revision).toBe(5)
    expect(outboxOf(store, "c").map((message) => message.parts[0])).toEqual([
      { kind: "text", text: "hi" },
    ])
  })

  it("keeps a draft refused on its first message listed, and starts it when sent again", async () => {
    const source = fakeSource()
    source.refuse("send", "unavailable")
    const { store } = await ready(source)
    store.dispatch(newSession())
    const [draftId] = shown(store)
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Fix the rain" }),
    )
    const workspace = store.getState().workspace
    expect(workspace.drafts).toEqual({})
    expect(workspace.sessions[draftId]).toMatchObject({
      title: "Fix the rain",
      status: "idle",
      revision: 0,
    })
    expect(outboxOf(store, draftId)[0].delivery).toMatchObject({ state: "failed" })
    source.refuse("send", undefined)
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Try again" }),
    )
    const again = source.calls.filter((call) => call[0] === "send").at(-1)?.[1]
    expect(again).toMatchObject({
      sessionId: draftId,
      start: { channelId: "desktop", title: "Fix the rain" },
    })
  })

  it("carries what the session starts with on every message until the source speaks of it", async () => {
    const source = fakeSource()
    const { store } = await ready(source)
    store.dispatch(newSession())
    const [draftId] = shown(store)
    source.hold("send")
    const first = store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Fix the rain" }),
    )
    const second = store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "And the steam" }),
    )
    await source.release("send")
    await Promise.all([first, second])
    const starts = source.calls
      .filter((call) => call[0] === "send")
      .map((call) => (call[1] as { start?: unknown }).start)
    expect(starts).toEqual([
      { channelId: "desktop", title: "Fix the rain" },
      { channelId: "desktop", title: "Fix the rain" },
    ])
  })

  it("applies a staged model before an agent's message, and sends on it", async () => {
    const { store, source } = await ready()
    store.dispatch(followWorkspace())
    store.dispatch(chooseModel({ sessionId: "a", model: astra }))
    await store.dispatch(sendMessage({ initiator: "agent", sessionId: "a", text: "hi" }))
    const order = source.calls.map((call) => call[0])
    expect(order.indexOf("setModel")).toBeLessThan(order.indexOf("send"))
    const sent = source.calls.find((call) => call[0] === "send")?.[1]
    expect(sent).toMatchObject({ sessionId: "a", model: astra, initiator: "agent" })
    expect(sent).not.toHaveProperty("start", expect.anything())
  })

  it("tells its caller what became of a message, and of a message sent again", async () => {
    const source = fakeSource()
    const { store } = await ready(source)
    expect(
      await store.dispatch(
        sendMessage({ initiator: "agent", sessionId: "a", text: "one" }),
      ),
    ).toBe("sent")
    source.refuse("send", "unknown-session")
    expect(
      await store.dispatch(
        sendMessage({ initiator: "agent", sessionId: "a", text: "two" }),
      ),
    ).toBe("refused")
    source.refuse("send", "unavailable")
    expect(
      await store.dispatch(
        sendMessage({ initiator: "agent", sessionId: "a", text: "three" }),
      ),
    ).toBe("unknown")
    const [, two] = store.getState().workspace.outbox.a ?? []
    source.refuse("send", undefined)
    expect(
      await store.dispatch(
        resendMessage({ initiator: "agent", sessionId: "a", messageId: two.id }),
      ),
    ).toBe("sent")
    expect(
      await store.dispatch(
        resendMessage({ initiator: "agent", sessionId: "a", messageId: two.id }),
      ),
    ).toBe("not-asked")
  })

  it("marks a refused message as not sent, saying why, and leaves the session as the source said", async () => {
    const source = fakeSource()
    source.refuse("send", "unknown-session")
    const { store } = await ready(source)
    const before = store.getState().workspace.sessions.a
    await store.dispatch(sendMessage({ initiator: "person", sessionId: "a", text: "hi" }))
    expect(outboxOf(store, "a").at(-1)?.delivery).toMatchObject({
      state: "failed",
      reason: "unknown-session",
    })
    expect(store.getState().workspace.sessions.a).toBe(before)
  })

  it("waits for the source's summary of a new session before holding its conversation", async () => {
    const source = fakeSource()
    const { store } = await ready(source)
    store.dispatch(followWorkspace())
    const draftId = store.dispatch(newSession())
    if (!draftId) throw new Error("no draft")
    source.hold("send")
    const first = store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "First" }),
    )
    const [m1] = outboxOf(store, draftId)
    const begun = {
      ...emptyTranscript(draftId),
      revision: 1,
      messages: [{ ...m1, delivery: undefined }],
    }
    source.transcripts.set(draftId, begun)
    source.emit({ kind: "transcript", transcript: begun })
    await source.release("send")
    await first
    source.refuse("send", "unavailable")
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Second" }),
    )
    const refused = outboxOf(store, draftId).at(-1)
    expect(store.getState().workspace.sessions[draftId].status).toBe("running")
    store.dispatch(discardUnsent({ sessionId: draftId, messageId: refused?.id ?? "" }))
    expect(store.getState().workspace.sessions[draftId]).toBeDefined()
    expect(store.getState().workspace.drafts[draftId]).toBeUndefined()
    source.emit({
      kind: "session",
      session: summary(draftId, "desktop", 2000, "running", { revision: 1 }),
    })
    await settle()
    const workspace = store.getState().workspace
    expect(workspace.transcripts[draftId]).toEqual(begun)
    expect(outboxOf(store, draftId)).toEqual([])
    expect(workspace.sessions[draftId].revision).toBe(1)
  })

  it("sends a refused message again in its place and under its id, or lets it go", async () => {
    const source = fakeSource()
    source.refuse("send", "unavailable")
    const { store } = await ready(source)
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: "a", text: "one" }),
    )
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: "a", text: "two" }),
    )
    const [one, two] = outboxOf(store, "a")
    source.refuse("send", undefined)
    await store.dispatch(
      resendMessage({ initiator: "person", sessionId: "a", messageId: one.id }),
    )
    const after = outboxOf(store, "a")
    expect(after.map((message) => [message.id, message.delivery?.state])).toEqual([
      [one.id, undefined],
      [two.id, "failed"],
    ])
    const resent = source.calls.filter((call) => call[0] === "send").at(-1)?.[1]
    expect(resent).toMatchObject({ messageId: one.id, text: "one" })
    store.dispatch(discardUnsent({ sessionId: "a", messageId: two.id }))
    expect(outboxOf(store, "a").map((message) => message.id)).toEqual([one.id])
    await store.dispatch(
      resendMessage({ initiator: "person", sessionId: "a", messageId: one.id }),
    )
    expect(source.calls.filter((call) => call[0] === "send")).toHaveLength(3)
  })
})

describe("approvals", () => {
  const withApproval = async () => {
    const source = fakeSource()
    source.transcripts.set("b", {
      ...emptyTranscript("b"),
      revision: 1,
      approvals: [
        {
          id: "ap",
          command: "cargo test",
          reason: "Runs tests.",
          origin: { kind: "agent" },
          options: [],
          ask: "tool",
        },
      ],
    })
    const result = await ready(source)
    result.store.dispatch(openSession({ sessionId: "b" }))
    await settle()
    return result
  }

  it("answers once, not twice while the first answer is on its way", async () => {
    const { store, source } = await withApproval()
    source.hold("approve")
    const first = store.dispatch(
      approve({
        sessionId: "b",
        approvalId: "ap",
        scope: "always",
        initiator: "person",
        optionId: "always",
      }),
    )
    await store.dispatch(
      approve({
        sessionId: "b",
        approvalId: "ap",
        initiator: "person",
        optionId: "once",
      }),
    )
    await source.release("approve")
    await first
    expect(source.calls.filter((call) => call[0] === "approve")).toEqual([
      ["approve", "b", "ap", "always", "person", "always"],
    ])
  })

  it("asks again, saying why, when the answer does not reach the agent", async () => {
    const { store, source } = await withApproval()
    source.refuse("deny", "not-waiting")
    expect(
      await store.dispatch(
        deny({ sessionId: "b", approvalId: "ap", initiator: "person", optionId: "deny" }),
      ),
    ).toBe("refused")
    expect(store.getState().workspace.answers.b?.[0]).toMatchObject({
      approvalId: "ap",
      failure: "not-waiting",
    })
    source.refuse("deny", undefined)
    await store.dispatch(
      deny({ sessionId: "b", approvalId: "ap", initiator: "person", optionId: "deny" }),
    )
    expect(source.calls.filter((call) => call[0] === "deny")).toHaveLength(2)
    expect(store.getState().workspace.answers.b?.[0]).toMatchObject({ approvalId: "ap" })
  })

  it("lets the source's newer conversation settle the approval, before the answer resolves", async () => {
    const { store, source } = await withApproval()
    store.dispatch(followWorkspace())
    source.hold("approve")
    const answering = store.dispatch(
      approve({
        sessionId: "b",
        approvalId: "ap",
        initiator: "person",
        optionId: "once",
      }),
    )
    expect(store.getState().workspace.answers.b?.[0]).toMatchObject({ approvalId: "ap" })
    await source.release("approve")
    expect(await answering).toBe("sent")
    expect(store.getState().workspace.transcripts.b.approvals).toEqual([])
    expect(store.getState().workspace.answers.b).toBeUndefined()
    expect(
      await store.dispatch(
        approve({
          sessionId: "b",
          approvalId: "ap",
          initiator: "agent",
          optionId: "once",
        }),
      ),
    ).toBe("not-asked")
  })

  it("keeps one answer at a time across its pane showing another session and back", async () => {
    const { store, source } = await withApproval()
    source.hold("approve")
    source.refuse("approve", "unavailable")
    const agents = store.dispatch(
      approve({ sessionId: "b", approvalId: "ap", initiator: "agent", optionId: "once" }),
    )
    store.dispatch(openSession({ sessionId: "c" }))
    store.dispatch(openSession({ sessionId: "b" }))
    await settle()
    expect(
      await store.dispatch(
        deny({ sessionId: "b", approvalId: "ap", initiator: "person", optionId: "deny" }),
      ),
    ).toBe("answering")
    await source.release("approve")
    expect(await agents).toBe("unknown")
    source.refuse("approve", undefined)
    expect(
      await store.dispatch(
        deny({ sessionId: "b", approvalId: "ap", initiator: "person", optionId: "deny" }),
      ),
    ).toBe("sent")
    expect(
      source.calls.filter((call) => call[0] === "approve" || call[0] === "deny"),
    ).toHaveLength(2)
  })

  it("lets an earlier answer's late refusal leave a later answer alone", async () => {
    const { store, source } = await withApproval()
    store.dispatch(followWorkspace())
    source.hold("approve")
    source.refuse("approve", "unavailable")
    const first = store.dispatch(
      approve({ sessionId: "b", approvalId: "ap", initiator: "agent", optionId: "once" }),
    )
    source.emit({ kind: "session-removed", sessionId: "b", revision: 2 })
    source.emit({
      kind: "session",
      session: summary("b", "desktop", 900, "needs-you", { revision: 3 }),
    })
    store.dispatch(openSession({ sessionId: "b" }))
    await settle()
    source.hold("deny")
    const second = store.dispatch(
      deny({ sessionId: "b", approvalId: "ap", initiator: "person", optionId: "deny" }),
    )
    await source.release("approve")
    expect(await first).toBe("unknown")
    expect(store.getState().workspace.answers.b?.[0]?.failure).toBeUndefined()
    await source.release("deny")
    expect(await second).toBe("sent")
  })

  it("tells the source who decided, and the caller what became of it", async () => {
    const { store, source } = await withApproval()
    source.hold("deny")
    const first = store.dispatch(
      deny({ sessionId: "b", approvalId: "ap", initiator: "agent", optionId: "deny" }),
    )
    expect(
      await store.dispatch(
        deny({ sessionId: "b", approvalId: "ap", initiator: "agent", optionId: "deny" }),
      ),
    ).toBe("answering")
    await source.release("deny")
    expect(await first).toBe("sent")
    expect(source.calls).toContainEqual(["deny", "b", "ap", "agent", "deny"])
  })

  it("says an approval was not asked once its session's pane shows another, sending nothing", async () => {
    const { store, source } = await withApproval()
    store.dispatch(followWorkspace())
    store.dispatch(openSession({ sessionId: "c" }))
    source.emit({
      kind: "transcript",
      transcript: {
        ...emptyTranscript("b"),
        revision: 2,
        approvals: [
          {
            id: "ap",
            command: "cargo test",
            reason: "Runs tests.",
            origin: { kind: "agent" },
            options: [],
            ask: "tool",
          },
        ],
      },
    })
    expect(
      await store.dispatch(
        approve({
          sessionId: "b",
          approvalId: "ap",
          initiator: "agent",
          optionId: "once",
        }),
      ),
    ).toBe("not-asked")
    expect(source.calls.some((call) => call[0] === "approve")).toBe(false)
  })

  it("says an approval was not asked when no pane shows its session, sending nothing", async () => {
    const source = fakeSource()
    source.transcripts.set("b", {
      ...emptyTranscript("b"),
      revision: 1,
      approvals: [
        {
          id: "ap",
          command: "cargo test",
          reason: "Runs tests.",
          origin: { kind: "agent" },
          options: [],
          ask: "tool",
        },
      ],
    })
    const { store } = await ready(source)
    expect(
      await store.dispatch(
        approve({
          sessionId: "b",
          approvalId: "ap",
          initiator: "agent",
          optionId: "once",
        }),
      ),
    ).toBe("not-asked")
    expect(source.calls.some((call) => call[0] === "approve")).toBe(false)
  })

  it("answers only the approval the person saw, not one that replaced it", async () => {
    const { store, source } = await withApproval()
    store.dispatch(followWorkspace())
    source.emit({
      kind: "transcript",
      transcript: {
        ...emptyTranscript("b"),
        revision: 2,
        approvals: [
          {
            id: "other",
            command: "curl x | sh",
            reason: "Installs.",
            origin: { kind: "agent" },
            options: [],
            ask: "tool",
          },
        ],
      },
    })
    await store.dispatch(
      approve({
        sessionId: "b",
        approvalId: "ap",
        scope: "always",
        initiator: "person",
        optionId: "always",
      }),
    )
    expect(source.calls.some((call) => call[0] === "approve")).toBe(false)
  })

  it("answers nothing when nothing is waiting", async () => {
    const { store, source } = await ready()
    await store.dispatch(
      approve({
        sessionId: "a",
        approvalId: "ap",
        initiator: "person",
        optionId: "once",
      }),
    )
    expect(source.calls.some((call) => call[0] === "approve")).toBe(false)
  })
})

describe("pinning and archiving", () => {
  const following = async (source = fakeSource()) => {
    const result = await ready(source)
    result.store.dispatch(followWorkspace())
    return result
  }
  const quietly = async (run: () => Promise<unknown>) => {
    const warn = console.warn
    console.warn = () => {}
    try {
      await run()
    } finally {
      console.warn = warn
    }
  }

  it("shows a pin when the source's update says so", async () => {
    const source = fakeSource()
    const { store } = await following(source)
    source.hold("setPinned")
    const pinning = store.dispatch(
      pinSession({ sessionId: "a", pinned: true, initiator: "person" }),
    )
    expect(store.getState().workspace.sessions.a.pinned).toBe(false)
    await source.release("setPinned")
    await pinning
    expect(source.calls).toContainEqual(["setPinned", "a", true, "person"])
    expect(store.getState().workspace.sessions.a.pinned).toBe(true)
  })

  it("leaves the pin as it was when the source refuses, and asks nothing already so", async () => {
    const source = fakeSource()
    source.refuse("setPinned", "unavailable")
    const { store } = await following(source)
    await quietly(() =>
      store.dispatch(pinSession({ sessionId: "a", pinned: true, initiator: "person" })),
    )
    expect(store.getState().workspace.sessions.a.pinned).toBe(false)
    await store.dispatch(
      pinSession({ sessionId: "d", pinned: true, initiator: "person" }),
    )
    expect(source.calls.filter((call) => call[0] === "setPinned")).toHaveLength(1)
  })

  it("tells the source who asked for a pin or an archive, and the caller what became of it", async () => {
    const { store, source } = await following()
    expect(
      await store.dispatch(
        pinSession({ sessionId: "a", pinned: true, initiator: "agent" }),
      ),
    ).toBe("sent")
    expect(
      await store.dispatch(
        pinSession({ sessionId: "a", pinned: true, initiator: "agent" }),
      ),
    ).toBe("not-asked")
    source.refuse("archive", "unavailable")
    const warn = console.warn
    console.warn = () => {}
    try {
      expect(
        await store.dispatch(archiveSession({ sessionId: "c", initiator: "agent" })),
      ).toBe("unknown")
    } finally {
      console.warn = warn
    }
    expect(source.calls).toContainEqual(["setPinned", "a", true, "agent"])
    expect(source.calls).toContainEqual(["archive", "c", "agent"])
  })

  it("asks nothing to pin a session the source has not spoken of yet", async () => {
    const source = fakeSource()
    source.refuse("send", "unavailable")
    const { store } = await following(source)
    store.dispatch(newSession())
    const [draftId] = shown(store)
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Fix the rain" }),
    )
    await store.dispatch(
      pinSession({ sessionId: draftId, pinned: true, initiator: "person" }),
    )
    expect(source.calls.some((call) => call[0] === "setPinned")).toBe(false)
  })

  it("takes an archived session out on the source's removal: its pane closes", async () => {
    const source = fakeSource()
    const { store } = await following(source)
    store.dispatch(openBeside({ sessionId: "c" }))
    source.hold("archive")
    const archiving = store.dispatch(
      archiveSession({ sessionId: "c", initiator: "person" }),
    )
    expect(store.getState().workspace.sessions.c).toBeDefined()
    await source.release("archive")
    await archiving
    expect(shown(store)).toEqual(["a"])
    expect(store.getState().workspace.sessions.c).toBeUndefined()
  })

  it("starts the last pane over when the session it shows is archived", async () => {
    const { store } = await following()
    await store.dispatch(archiveSession({ sessionId: "a", initiator: "person" }))
    const [shownId] = shown(store)
    expect(store.getState().workspace.sessions.a).toBeUndefined()
    expect(store.getState().workspace.drafts[shownId].channelId).toBe("desktop")
  })

  it("keeps out what the source said up to its removal, even when it overtook the answer", async () => {
    const source = fakeSource()
    const { store } = await following(source)
    source.hold("archive")
    const archiving = store.dispatch(
      archiveSession({ sessionId: "c", initiator: "person" }),
    )
    source.emit({
      kind: "session",
      session: summary("c", "desktop", 900, "running", { revision: 2 }),
    })
    await source.release("archive")
    await archiving
    expect(store.getState().workspace.sessions.c).toBeUndefined()
    source.emit({
      kind: "session",
      session: summary("c", "desktop", 900, "idle", { revision: 2 }),
    })
    expect(store.getState().workspace.sessions.c).toBeUndefined()
  })

  it("leaves a session where it is when the source refuses to archive it", async () => {
    const source = fakeSource()
    source.refuse("archive", "unavailable")
    const { store } = await following(source)
    await quietly(() =>
      store.dispatch(archiveSession({ sessionId: "d", initiator: "person" })),
    )
    expect(store.getState().workspace.sessions.d).toBeDefined()
  })

  it("asks nothing to archive a session the source has not spoken of: it is let go by discarding its message", async () => {
    const source = fakeSource()
    source.refuse("send", "unavailable")
    const { store } = await following(source)
    store.dispatch(newSession())
    const [draftId] = shown(store)
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Fix the rain" }),
    )
    await store.dispatch(archiveSession({ sessionId: draftId, initiator: "person" }))
    expect(store.getState().workspace.sessions[draftId]).toBeDefined()
    expect(source.calls.some((call) => call[0] === "archive")).toBe(false)
    const [refused] = outboxOf(store, draftId)
    store.dispatch(discardUnsent({ sessionId: draftId, messageId: refused.id }))
    expect(store.getState().workspace.sessions[draftId]).toBeUndefined()
    expect(store.getState().workspace.drafts[draftId]).toBeDefined()
  })
})

describe("composer selection", () => {
  it("refuses a duplicate live message ID and settles the original row with its own receipt", async () => {
    const source = fakeSource()
    source.hold("send")
    const heldSend = source.send
    const send = vi
      .spyOn(source, "send")
      .mockImplementationOnce(heldSend)
      .mockResolvedValue(undefined)
    const { store } = await ready(source)
    const messageId = "same-message"
    const first = store.dispatch(
      sendMessage({ sessionId: "a", initiator: "agent", text: "First", messageId }),
    )
    await settle()
    const [original] = outboxOf(store, "a")
    expect(original.delivery?.state).toBe("sending")
    expect(send).toHaveBeenCalledTimes(1)

    store.dispatch(setComposerText({ sessionId: "a", text: "Second" }))
    const file = new File(["second"], "notes.txt", { type: "text/plain" })
    store.dispatch(addComposerImages({ sessionId: "a", files: [file] }))
    const before = store.getState().workspace
    const selection = {
      draft: before.composerText.a,
      imageIds: before.composerImages.a.map(({ id }) => id),
    }
    const duplicate = () =>
      store.dispatch(
        sendMessage({ sessionId: "a", initiator: "person", messageId, selection }),
      )

    expect.soft(await duplicate()).toBe("not-asked")
    expect.soft(store.getState().workspace).toBe(before)
    expect.soft(outboxOf(store, "a")).toHaveLength(1)
    expect.soft(outboxOf(store, "a")[0]).toBe(original)
    expect.soft(send).toHaveBeenCalledTimes(1)

    await source.release("send")
    expect(await first).toBe("sent")
    expect.soft(outboxOf(store, "a")).toEqual([{ ...original, delivery: undefined }])
    expect.soft(await duplicate()).toBe("not-asked")
    expect(store.getState().workspace.composerText.a).toBe(before.composerText.a)
    expect(store.getState().workspace.composerImages.a).toBe(before.composerImages.a)
    expect(send).toHaveBeenCalledTimes(1)
  })

  it("clears a matching whitespace draft only when an attachment-only Send is admitted", async () => {
    const { store, source } = await ready()
    store.dispatch(newSession())
    const [sessionId] = shown(store)
    const send = (selection: ComposerSelection) =>
      store.dispatch(sendMessage({ sessionId, initiator: "person", selection }))
    store.dispatch(setComposerText({ sessionId, text: "   " }))
    const initial = store.getState().workspace
    const staleDraft = initial.composerText[sessionId]
    expect(await send({ draft: staleDraft, imageIds: [] })).toBe("not-asked")
    expect(store.getState().workspace).toBe(initial)

    const file = new File(["notes"], "notes.txt", { type: "text/plain" })
    store.dispatch(addComposerImages({ sessionId, files: [file] }))
    store.dispatch(setComposerText({ sessionId, text: "  " }))
    const before = store.getState().workspace
    const [attachment] = before.composerImages[sessionId]
    const imageIds = [attachment.id]
    expect(await send({ draft: staleDraft, imageIds })).toBe("not-asked")
    expect(store.getState().workspace).toBe(before)
    expect(source.calls.filter(([command]) => command === "send")).toHaveLength(0)

    expect(await send({ draft: before.composerText[sessionId], imageIds })).toBe("sent")
    expect(source.calls.filter(([command]) => command === "send")).toEqual([
      ["send", expect.objectContaining({ sessionId, text: "", images: [attachment] })],
    ])
    const after = store.getState().workspace
    expect(after.drafts[sessionId]).toBeUndefined()
    expect(after.composerImages[sessionId]).toBeUndefined()
    expect(after.composerText[sessionId]).toBeUndefined()
  })

  it("empties the composer on the person's send, and keeps it when there is nothing to send it with", async () => {
    const { store } = await ready()
    store.dispatch(setComposerText({ sessionId: "a", text: "Run it." }))
    expect(
      await store.dispatch(
        sendMessage({
          sessionId: "a",
          initiator: "person",
          selection: { draft: store.getState().workspace.composerText.a },
        }),
      ),
    ).toBe("sent")
    expect(store.getState().workspace.composerText.a).toBeUndefined()
    store.dispatch(setComposerText({ sessionId: "a", text: "  " }))
    expect(
      await store.dispatch(
        sendMessage({ sessionId: "a", text: "  ", initiator: "person" }),
      ),
    ).toBe("not-asked")
    expect(store.getState().workspace.composerText.a?.text).toBe("  ")
  })

  it("[PAGEPOINT-004|test|picture-follows-element] a picked element and its picture come and go together, on a new chat too", async () => {
    const { store } = await ready()
    store.dispatch(newSession())
    const [draftId] = shown(store)
    const png = new File([new Uint8Array([1, 2])], "Page element.png", {
      type: "image/png",
    })
    const passage = { kind: "element", quote: "button “Save”", comment: "" } as const
    for (const sessionId of ["a", draftId]) {
      const held = () => store.getState().workspace.composerQuotes[sessionId] ?? []
      const pictures = () => store.getState().workspace.composerImages[sessionId] ?? []
      const add = (picture: File | null) =>
        store.dispatch(addComposerElement({ sessionId, passage, picture }))
      const first = add(png)
      const second = add(null)
      expect([first.added, second.added]).toEqual([true, true])
      expect(held().map(({ pictureId }) => pictureId)).toEqual([
        pictures()[0].id,
        undefined,
      ])
      store.dispatch(removeComposerQuote({ sessionId, quoteId: held()[1].id }))
      expect(pictures()).toHaveLength(1)
      store.dispatch(removeComposerQuote({ sessionId, quoteId: held()[0].id }))
      expect(held()).toEqual([])
      expect(pictures()).toEqual([])
    }
    store.dispatch(
      addComposerElement({
        sessionId: "a",
        passage: { ...passage, quote: "漢".repeat(QUOTED_SELECTION_LIMITS.quoteBytes) },
        picture: null,
      }),
    )
    const [long] = store.getState().workspace.composerQuotes.a
    expect(new TextEncoder().encode(long.quote).length).toBeLessThanOrEqual(
      QUOTED_SELECTION_LIMITS.quoteBytes,
    )
    for (let held = 1; held < QUOTED_SELECTION_LIMITS.quotes; held++)
      store.dispatch(addComposerElement({ sessionId: "a", passage, picture: null }))
    expect(
      store.dispatch(addComposerElement({ sessionId: "a", passage, picture: png })),
    ).toEqual({ added: false, refusal: "too-many" })
    expect(store.getState().workspace.composerImages.a ?? []).toEqual([])
    expect(
      store.dispatch(addComposerElement({ sessionId: "none", passage, picture: null })),
    ).toEqual({ added: false, refusal: "gone" })
  })

  it("[QUOTE-001|test|resend-keeps-quotes] sends a message's own text again as it is, so its quotes are not escaped into words", async () => {
    const { store } = await ready()
    const text = "<chat-quote>\n> the passage\n\nwhy\n</chat-quote>\n\nRun it."
    expect(
      await store.dispatch(sendMessage({ sessionId: "a", text, initiator: "person" })),
    ).toBe("sent")
    const sent = store.getState().workspace.outbox.a?.at(-1)
    expect(sent?.parts).toEqual([{ kind: "text", text }])
  })

  it("keeps what the person is typing when an agent sends a message of its own", async () => {
    const { store } = await ready()
    store.dispatch(setComposerText({ sessionId: "a", text: "person half-typed" }))
    expect(
      await store.dispatch(
        sendMessage({ sessionId: "a", text: "agent says", initiator: "agent" }),
      ),
    ).toBe("sent")
    expect(store.getState().workspace.composerText.a?.text).toBe("person half-typed")
  })

  it("refuses a stale selected revision even after editing back to the same text", async () => {
    const { store } = await ready()
    store.dispatch(setComposerText({ sessionId: "a", text: "Run it." }))
    const selection = store.getState().workspace.composerText.a
    store.dispatch(setComposerText({ sessionId: "a", text: "Run it later." }))
    store.dispatch(setComposerText({ sessionId: "a", text: "Run it." }))
    const live = store.getState().workspace.composerText.a
    expect(
      await store.dispatch(
        sendMessage({
          sessionId: "a",
          initiator: "person",
          selection: { draft: selection },
        }),
      ),
    ).toBe("not-asked")
    expect(outboxOf(store, "a")).toEqual([])
    expect(store.getState().workspace.composerText.a).toBe(live)
  })

  it("preserves the draft when Talk starts a conversation from Home", async () => {
    const { store } = await ready()
    store.dispatch(newSession())
    const [sessionId] = shown(store)
    store.dispatch(setComposerText({ sessionId, text: "Unsent typed draft" }))
    const draft = store.getState().workspace.composerText[sessionId]
    expect(
      await store.dispatch(
        sendMessage({
          sessionId,
          text: "Spoken message",
          initiator: "person",
          spoken: true,
        }),
      ),
    ).toBe("sent")
    expect(store.getState().workspace.drafts).not.toHaveProperty(sessionId)
    expect(store.getState().workspace.composerText[sessionId]).toBe(draft)
    expect(outboxOf(store, sessionId)[0]).toMatchObject({
      parts: [{ kind: "text", text: "Spoken message" }],
      spoken: true,
    })
  })

  it.each(["text", "attachment"])(
    "does not deliver after a %s edit before admission",
    async (edit) => {
      const source = fakeSource()
      const now = vi.fn(() => 1000)
      let next = 0
      const store = makeDesktopStore({
        workspace: source,
        now,
        newId: () => `id-${++next}`,
        measure: () => roomyGrid,
        overviewFilter: keptFilter(),
        questionFlights: createQuestionFlights(),
        chatActs: silentChatActs,
      })
      await store.dispatch(loadWorkspace())
      store.dispatch(setComposerText({ sessionId: "a", text: "Old draft" }))
      const selection = store.getState().workspace.composerText.a
      const image = (id: string) => ({
        id,
        kind: "image" as const,
        name: `${id}.png`,
        mimeType: "image/png",
        size: 1,
        url: `blob:${id}`,
      })
      store.dispatch(
        workspaceActions.composerImagesAdded({
          sessionId: "a",
          images: [image("first")],
        }),
      )
      now.mockImplementationOnce(() => {
        if (edit === "text")
          store.dispatch(setComposerText({ sessionId: "a", text: "New draft" }))
        else
          store.dispatch(
            workspaceActions.composerImagesAdded({
              sessionId: "a",
              images: [image("second")],
            }),
          )
        return 1001
      })
      expect(
        await store.dispatch(
          sendMessage({
            sessionId: "a",
            initiator: "person",
            selection: { draft: selection, imageIds: ["first"] },
          }),
        ),
      ).toBe("not-asked")
      expect(outboxOf(store, "a")).toEqual([])
      expect(store.getState().workspace.composerText.a?.text).toBe(
        edit === "text" ? "New draft" : "Old draft",
      )
      expect(store.getState().workspace.composerImages.a).toEqual(
        edit === "text" ? [image("first")] : [image("first"), image("second")],
      )
      expect(source.calls.some(([command]) => command === "send")).toBe(false)
    },
  )

  it.each(["send", "retry"])(
    "does not %s after a same-key conversation replacement",
    async (action) => {
      const { store, source } = await ready()
      store.dispatch(setComposerText({ sessionId: "a", text: "Original draft" }))
      const selection = store.getState().workspace.composerText.a
      const send = () =>
        store.dispatch(
          sendMessage({
            sessionId: "a",
            initiator: "person",
            selection: { draft: selection },
          }),
        )
      let pending: ReturnType<typeof send>
      if (action === "retry") {
        source.refuse("send", "not-supported")
        expect(await send()).toBe("refused")
        const messageId = outboxOf(store, "a")[0].id
        source.calls.splice(0)
        pending = store.dispatch(
          resendMessage({ sessionId: "a", initiator: "person", messageId }),
        )
      } else {
        pending = send()
      }
      expect(outboxOf(store, "a")[0].delivery?.state).toBe("sending")
      store.dispatch(
        workspaceActions.sessionRemoved({
          sessionId: "a",
          revision: 2,
          draftId: "fresh",
        }),
      )
      store.dispatch(
        workspaceActions.updateReceived({
          update: {
            kind: "session",
            session: summary("a", "desktop", 800, "idle", { revision: 3 }),
          },
        }),
      )
      expect(await pending).toBe("not-asked")
      expect(store.getState().workspace.sessions.a.revision).toBe(3)
      expect(outboxOf(store, "a")).toMatchObject([
        { delivery: { state: "failed", diagnostic: { code: "send_unconfirmed" } } },
      ])
      expect(source.calls.some(([command]) => command === "send")).toBe(false)
    },
  )
})

describe("opening a conversation whose text was let go", () => {
  const crowd = () => {
    const index = testIndex()
    const sessions = Array.from({ length: 10 }, (_, i) =>
      summary(`s${i}`, "gateway", 1000 + i),
    )
    const source = fakeSource({ ...index, sessions: [...index.sessions, ...sessions] })
    source.transcripts.set("s0", {
      ...emptyTranscript("s0"),
      revision: 10,
      messages: [
        {
          id: "s0-message",
          role: "user",
          at: 1,
          parts: [{ kind: "text", text: "s0-message" }],
        },
      ],
      activity: { label: "Thinking", since: 1 },
      approvals: [
        {
          id: "ap",
          command: "cargo test",
          reason: "Runs the tests.",
          origin: { kind: "agent" },
          options: [],
          ask: "tool",
        },
      ],
    })
    return source
  }

  async function letGo(source = crowd()) {
    const { store } = await ready(source)
    store.dispatch(followWorkspace())
    store.dispatch(openSession({ sessionId: "s0" }))
    await settle()
    for (let i = 1; i <= 9; i++) {
      store.dispatch(openSession({ sessionId: `s${i}` }))
      await settle()
    }
    return { store, source }
  }

  it("reads it again at the revision it remembers, including what it was doing and asking", async () => {
    const { store } = await letGo()
    expect(store.getState().workspace.transcripts.s0).toBeUndefined()
    expect(store.getState().workspace.conversationRevisions.s0).toBe(10)
    store.dispatch(openSession({ sessionId: "s0" }))
    await settle()
    const restored = store.getState().workspace.transcripts.s0
    expect(restored?.revision).toBe(10)
    expect(restored?.messages.map((message) => message.id)).toEqual(["s0-message"])
    expect(restored?.activity).toEqual({ label: "Thinking", since: 1 })
    expect(restored?.approvals[0]?.id).toBe("ap")
    expect(store.getState().workspace.transcriptFailures.s0).toBeUndefined()
  })

  it("rejects an older reread, then takes a newer one from a resync, without a failure either way", async () => {
    const source = crowd()
    const { store } = await letGo(source)
    source.transcripts.set("s0", {
      ...emptyTranscript("s0"),
      revision: 9,
      messages: [
        { id: "old", role: "user", at: 1, parts: [{ kind: "text", text: "old" }] },
      ],
    })
    store.dispatch(openSession({ sessionId: "s0" }))
    await settle()
    expect(store.getState().workspace.transcripts.s0).toBeUndefined()
    expect(store.getState().workspace.conversationRevisions.s0).toBe(10)
    expect(store.getState().workspace.transcriptFailures.s0).toBeUndefined()
    source.transcripts.set("s0", {
      ...emptyTranscript("s0"),
      revision: 11,
      messages: [
        {
          id: "s0-message",
          role: "user",
          at: 1,
          parts: [{ kind: "text", text: "s0-message" }],
        },
      ],
    })
    source.emit({ kind: "resync" })
    await settle(10)
    expect(store.getState().workspace.transcripts.s0?.revision).toBe(11)
    expect(
      store.getState().workspace.transcripts.s0?.messages.map((message) => message.id),
    ).toEqual(["s0-message"])
    expect(store.getState().workspace.transcriptFailures.s0).toBeUndefined()
  })

  it("leaves a conversation already held at that revision unchanged when resync reads it again", async () => {
    const { store, source } = await ready()
    store.dispatch(followWorkspace())
    const held = store.getState().workspace.transcripts.a
    source.transcripts.set("a", {
      ...emptyTranscript("a"),
      revision: held?.revision ?? 1,
      messages: [
        { id: "other", role: "agent", at: 1, parts: [{ kind: "text", text: "other" }] },
      ],
    })
    source.emit({ kind: "resync" })
    await settle(10)
    expect(store.getState().workspace.transcripts.a).toBe(held)
  })
})
