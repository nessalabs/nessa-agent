import { afterEach, describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createDraftKeeper } from "../../application/draft-keeper"
import type {
  ChannelSource,
  KeptDraftStore,
  OutgoingMessage,
} from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import { DEFAULT_CHANNEL_ID, qualifyEntityId } from "../../model/gateway-id"
import type { DraftImage } from "../../model/draft-images"
import type { KeptDraft } from "../../model/kept-draft"
import { emptyTranscript, type TurnMessage } from "../../model/transcript"
import type { WorkspaceIndex } from "../../model/workspace-index"
import {
  fakeSource,
  keptFilter,
  listCatalog,
  opus,
  outboxOf,
  roomyGrid,
  settle,
  shown,
  summary,
  testIndex,
  silentChatActs,
} from "../../testing"
import { chooseBase } from "./base-commands"
import {
  addComposerQuote,
  chooseAccess,
  chooseModel,
  discardUnsent,
  loadWorkspace,
  newSession,
  openSession,
  resendMessage,
  sendMessage,
  setComposerText,
} from "./commands"
import { selectBaseFrom, selectBaseIsOpen } from "./selectors"
import { resendable } from "../../ui/failure-copy"
import { workspaceActions } from "./slice"

afterEach(() => vi.unstubAllGlobals())

type Disk = Map<string, KeptDraft>
let ids = 0

function openApp(
  disk: Disk,
  {
    source = fakeSource(),
    read,
    branches,
  }: {
    source?: ReturnType<typeof fakeSource>
    read?: Promise<void>
    branches?: ChannelSource["branches"]
  } = {},
) {
  const kept: KeptDraftStore = {
    async read() {
      await read
      return structuredClone([...disk.values()])
    },
    async write(changes) {
      for (const [id, draft] of changes)
        if (draft) disk.set(id, structuredClone(draft))
        else disk.delete(id)
    },
  }
  const store = makeDesktopStore({
    workspace: source,
    now: () => 1000,
    newId: () => `id-${++ids}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    ...(branches ? { channels: { branches } as unknown as ChannelSource } : {}),
    chatActs: silentChatActs,
    draftKeeper: createDraftKeeper({
      store: kept,
      gateways: {
        lasting: (id) => id,
        current: (name) => name,
        standing: () => "here",
        onChange: () => {},
      },
      after: () => undefined,
    }),
  })
  listCatalog(store)
  return { store, source }
}

async function opened(disk: Disk, options?: Parameters<typeof openApp>[1]) {
  const app = openApp(disk, options)
  await app.store.dispatch(loadWorkspace())
  await settle(20)
  return app
}

type Store = ReturnType<typeof openApp>["store"]
const textIn = (store: Store, id: string) =>
  store.getState().workspace.composerText[id]?.text

function send(store: Store, sessionId: string) {
  const { composerText, composerQuotes } = store.getState().workspace
  return store.dispatch(
    sendMessage({
      initiator: "person",
      sessionId,
      selection: {
        draft: composerText[sessionId],
        quoteIds: (composerQuotes[sessionId] ?? []).map((quote) => quote.id),
      },
    }),
  )
}

const sentIds = (source: ReturnType<typeof fakeSource>) =>
  source.calls.flatMap(([method, message]) =>
    method === "send" ? [(message as { messageId: string }).messageId] : [],
  )

function arrives(source: ReturnType<typeof fakeSource>, sessionId: string, id: string) {
  const held = source.transcripts.get(sessionId) ?? emptyTranscript(sessionId)
  source.transcripts.set(sessionId, {
    ...held,
    revision: held.revision + 1,
    messages: [{ id, role: "user", at: 1, parts: [{ kind: "text", text: "sent" }] }],
  })
}

function unlist(store: Store, sessionId: string, revision = 9) {
  store.dispatch(workspaceActions.sessionRemoved({ sessionId, revision, draftId: "x" }))
}

const listWithout = (sessionId: string): WorkspaceIndex => ({
  ...testIndex(),
  sessions: testIndex().sessions.filter((session) => session.id !== sessionId),
})

const picture: DraftImage = {
  id: "i",
  kind: "image",
  name: "a.png",
  mimeType: "image/png",
  size: 1,
  url: "blob:a",
}

const lostPicture: DraftImage = { ...picture, url: "", lost: true }

describe("drafts after a restart", () => {
  it("[DRAFTKEEP-001|unit|chat-draft-comes-back] brings back a chat's text and quotes", async () => {
    const disk: Disk = new Map()
    const { store } = await opened(disk)
    store.dispatch(openSession({ sessionId: "b" }))
    store.dispatch(setComposerText({ sessionId: "b", text: "half a thought" }))
    store.dispatch(addComposerQuote({ sessionId: "b", quote: "a line", comment: "why?" }))
    await settle(20)

    const again = await opened(disk)
    expect(textIn(again.store, "b")).toBe("half a thought")
    expect(again.store.getState().workspace.composerQuotes.b).toMatchObject([
      { quote: "a line", comment: "why?" },
    ])
    again.store.dispatch(setComposerText({ sessionId: "b", text: "" }))
    again.store.dispatch(
      workspaceActions.composerQuoteRemoved({
        sessionId: "b",
        quoteId: again.store.getState().workspace.composerQuotes.b?.[0]?.id ?? "",
      }),
    )
    await settle(20)
    expect(disk.size).toBe(0)
  })

  it("[DRAFTKEEP-001|unit|new-chat-draft-comes-back] finds an unstarted chat again in New chat, with its model and access", async () => {
    const disk: Disk = new Map()
    const { store } = await opened(disk)
    store.dispatch(newSession({ channelId: "empty" }))
    const [draftId] = shown(store).slice(-1)
    store.dispatch(chooseModel({ sessionId: draftId, model: opus }))
    store.dispatch(
      chooseAccess({ sessionId: draftId, mode: "auto", initiator: "person" }),
    )
    store.dispatch(setComposerText({ sessionId: draftId, text: "a new idea" }))
    await settle(20)

    const again = await opened(disk)
    again.store.dispatch(newSession({ channelId: "empty" }))
    expect(shown(again.store)).toContain(draftId)
    const state = again.store.getState().workspace
    expect(textIn(again.store, draftId)).toBe("a new idea")
    expect(state.drafts[draftId]?.model).toEqual(opus)
    expect(state.accessChoices[draftId]?.mode).toBe("auto")
  })

  it("[BASECHOICE-004|unit|comes-back] finds an unstarted chat's place again, and a chat that got no answer keeps it", async () => {
    const disk: Disk = new Map()
    const { store, source } = await opened(disk)
    store.dispatch(newSession({ channelId: "empty" }))
    const [draftId] = shown(store).slice(-1)
    store.dispatch(chooseBase({ sessionId: draftId, from: "older" }))
    store.dispatch(setComposerText({ sessionId: draftId, text: "a new idea" }))
    await settle(20)

    const again = await opened(disk)
    again.store.dispatch(newSession({ channelId: "empty" }))
    expect(selectBaseFrom(again.store.getState(), draftId)).toBe("older")
    expect(selectBaseIsOpen(again.store.getState(), draftId)).toBe(true)

    source.hold("send")
    void send(store, draftId)
    await settle(20)
    const later = await opened(disk)
    expect(selectBaseFrom(later.store.getState(), draftId)).toBe("older")
    expect(selectBaseIsOpen(later.store.getState(), draftId)).toBe(false)
  })

  it.each([true, false])(
    "[BASECHOICE-006|unit|asks-the-same-after-a-restart] asks the same after a restart, also when an earlier message was refused: %s",
    async (wasRefused) => {
      const disk: Disk = new Map()
      const { store, source } = await opened(disk)
      store.dispatch(workspaceActions.startsByItselfSet({ byItself: true }))
      store.dispatch(newSession({ channelId: "empty" }))
      const [draftId] = shown(store).slice(-1)
      source.hold("send")
      store.dispatch(setComposerText({ sessionId: draftId, text: "first" }))
      void send(store, draftId)
      await settle(20)
      if (wasRefused)
        store.dispatch(
          workspaceActions.baseRefused({
            sessionId: draftId,
            messageId: outboxOf(store, draftId)[0].id,
          }),
        )
      await settle(20)

      const later = await opened(disk)
      const choice = later.store.getState().workspace.baseChoices[draftId]
      expect(choice).toMatchObject({ byItself: true, state: "unsure" })
    },
  )

  it("[BASECHOICE-008|unit|restart-before-it-was-asked] reads the branches again after a restart that came before they were read", async () => {
    const disk: Disk = new Map()
    const own = workspaceActions.startsInOwnWorktreeSet({ own: true })
    const { store, source } = await opened(disk, {
      branches: () => new Promise(() => {}),
    })
    store.dispatch(own)
    store.dispatch(newSession({ channelId: "empty" }))
    const [draftId] = shown(store).slice(-1)
    store.dispatch(setComposerText({ sessionId: draftId, text: "first" }))
    void send(store, draftId)
    await settle(20)
    expect(source.calls.filter(([method]) => method === "send")).toEqual([])

    const later = await opened(disk, {
      branches: async () => ({ items: ["main"], current: "main", whole: true }),
    })
    later.store.dispatch(own)
    expect(selectBaseIsOpen(later.store.getState(), draftId)).toBe(true)
    const messageId = outboxOf(later.store, draftId)[0].id
    await later.store.dispatch(
      resendMessage({ initiator: "person", sessionId: draftId, messageId }),
    )
    const starts = later.source.calls.flatMap(([method, message]) =>
      method === "send" ? [(message as OutgoingMessage).start?.base] : [],
    )
    expect(starts).toEqual([{ branch: "main", ownCopy: true }])
  })

  it("[BASECHOICE-004|unit|second-message-on-its-way] stays closed after a restart while another first message may still arrive", async () => {
    const disk: Disk = new Map()
    const { store, source } = await opened(disk)
    store.dispatch(newSession({ channelId: "empty" }))
    const [draftId] = shown(store).slice(-1)
    store.dispatch(chooseBase({ sessionId: draftId, from: "older" }))
    source.hold("send")
    store.dispatch(setComposerText({ sessionId: draftId, text: "first" }))
    void send(store, draftId)
    await settle(20)
    store.dispatch(setComposerText({ sessionId: draftId, text: "second" }))
    void send(store, draftId)
    await settle(20)
    expect(outboxOf(store, draftId)).toHaveLength(2)
    store.dispatch(
      workspaceActions.baseRefused({
        sessionId: draftId,
        messageId: outboxOf(store, draftId)[0].id,
      }),
    )
    await settle(20)

    const later = await opened(disk)
    expect(selectBaseIsOpen(later.store.getState(), draftId)).toBe(false)
    expect(selectBaseFrom(later.store.getState(), draftId)).toBe("older")
  })

  it("[BASECHOICE-004|unit|failed-before-it-was-asked] stays open after a restart when the message never left the window", async () => {
    const disk: Disk = new Map()
    const { store } = await opened(disk)
    store.dispatch(newSession({ channelId: "empty" }))
    const [draftId] = shown(store).slice(-1)
    store.dispatch(setComposerText({ sessionId: draftId, text: "first" }))
    const sent = send(store, draftId)
    store.dispatch(
      workspaceActions.sendFailed({
        sessionId: draftId,
        messageId: outboxOf(store, draftId)[0].id,
        reason: "not-supported",
        diagnostic: { code: "profile_required", message: "Choose a profile." },
      }),
    )
    await sent
    await settle(20)

    const later = await opened(disk)
    expect(selectBaseIsOpen(later.store.getState(), draftId)).toBe(true)
  })

  it("[BASECHOICE-004|unit|kept-without-a-place] keeps the project's folder for a message an older window sent", async () => {
    const disk: Disk = new Map()
    const { store, source } = await opened(disk)
    store.dispatch(newSession({ channelId: "empty" }))
    const [draftId] = shown(store).slice(-1)
    source.hold("send")
    store.dispatch(setComposerText({ sessionId: draftId, text: "first" }))
    void send(store, draftId)
    await settle(20)
    const { base: _base, ...older } = disk.get(draftId) as KeptDraft
    disk.set(draftId, older)

    const later = await opened(disk)
    expect(selectBaseIsOpen(later.store.getState(), draftId)).toBe(false)
    expect(selectBaseFrom(later.store.getState(), draftId)).toBeUndefined()
  })

  it("[DRAFTKEEP-002|unit|late-read-joins] puts kept text before what was typed since the app opened", async () => {
    const disk: Disk = new Map()
    const first = await opened(disk)
    first.store.dispatch(setComposerText({ sessionId: "b", text: "kept" }))
    await settle(20)

    let release = () => {}
    const read = new Promise<void>((resolve) => (release = resolve))
    const { store } = await opened(disk, { read })
    store.dispatch(setComposerText({ sessionId: "b", text: "typed" }))
    await settle(20)
    expect(disk.get("b")?.text).toBe("kept")
    release()
    await settle(20)
    expect(textIn(store, "b")).toBe("kept\ntyped")
    expect(disk.get("b")?.text).toBe("kept\ntyped")
  })

  it("[DRAFTKEEP-003|unit|sent-text-does-not-return] drops kept text whose message the chat already shows", async () => {
    const disk: Disk = new Map()
    const first = await opened(disk)
    first.store.dispatch(setComposerText({ sessionId: "b", text: "did it arrive?" }))
    await settle(20)
    const written = new Map(disk)
    await send(first.store, "b")
    const [messageId] = sentIds(first.source)
    expect(written.get("b")?.messageId).toBe(messageId)

    const source = fakeSource()
    arrives(source, "b", messageId)
    const { store } = await opened(written, { source })
    expect(textIn(store, "b")).toBe("did it arrive?")
    store.dispatch(openSession({ sessionId: "b" }))
    await settle(20)
    expect(textIn(store, "b")).toBeUndefined()
    expect(written.size).toBe(0)
  })

  it("[DRAFTKEEP-003|unit|same-id-until-edited] sends kept text under its first id, and edited text under a new one", async () => {
    const disk: Disk = new Map()
    const first = await opened(disk)
    first.store.dispatch(setComposerText({ sessionId: "b", text: "one" }))
    await settle(20)
    const kept = disk.get("b")?.messageId

    const same = await opened(new Map(disk))
    await send(same.store, "b")
    expect(sentIds(same.source)).toEqual([kept])

    const edited = await opened(new Map(disk))
    edited.store.dispatch(setComposerText({ sessionId: "b", text: "one more" }))
    await send(edited.store, "b")
    expect(sentIds(edited.source)).toHaveLength(1)
    expect(sentIds(edited.source)).not.toContain(kept)
  })

  it("[DRAFTKEEP-004|unit|unconfirmed-comes-back] shows a message that was still on its way, and sends it again only when asked", async () => {
    const disk: Disk = new Map()
    const first = await opened(disk)
    first.source.hold("send")
    first.store.dispatch(setComposerText({ sessionId: "b", text: "on its way" }))
    void send(first.store, "b")
    await settle(20)
    const [messageId] = outboxOf(first.store, "b").map((message) => message.id)

    const { store, source } = await opened(disk)
    expect(textIn(store, "b")).toBeUndefined()
    expect(outboxOf(store, "b")).toMatchObject([
      {
        id: messageId,
        delivery: { state: "failed", diagnostic: { code: "send_unconfirmed" } },
      },
    ])
    expect(sentIds(source)).toEqual([])
    await store.dispatch(
      resendMessage({ sessionId: "b", messageId, initiator: "person" }),
    )
    expect(sentIds(source)).toEqual([messageId])
  })

  it("[DRAFTKEEP-004|unit|unconfirmed-first-message] brings back a chat whose first message was not confirmed", async () => {
    const disk: Disk = new Map()
    const first = await opened(disk)
    first.source.hold("send")
    first.store.dispatch(newSession({ channelId: "empty" }))
    const [draftId] = shown(first.store).slice(-1)
    first.store.dispatch(setComposerText({ sessionId: draftId, text: "first words" }))
    void send(first.store, draftId)
    await settle(20)
    const messageId = outboxOf(first.store, draftId)[0]?.id ?? ""

    const { store, source } = await opened(new Map(disk))
    expect(store.getState().workspace.sessions[draftId]).toMatchObject({
      title: "First words",
      status: "idle",
      channelId: "empty",
    })
    await store.dispatch(
      resendMessage({ sessionId: draftId, messageId, initiator: "person" }),
    )
    expect(source.calls.filter(([method]) => method === "send")).toMatchObject([
      ["send", { sessionId: draftId, messageId, start: { channelId: "empty" } }],
    ])

    const dismissed = await opened(new Map(disk))
    dismissed.store.dispatch(openSession({ sessionId: draftId }))
    dismissed.store.dispatch(discardUnsent({ sessionId: draftId, messageId }))
    expect(dismissed.store.getState().workspace.drafts[draftId]).toBeDefined()
  })

  it("[DRAFTKEEP-005|unit|deleted-is-forgotten] forgets the draft of a chat that is gone, now or while the app was closed", async () => {
    const disk: Disk = new Map()
    const first = await opened(disk)
    first.store.dispatch(setComposerText({ sessionId: "b", text: "about b" }))
    first.store.dispatch(setComposerText({ sessionId: "c", text: "about c" }))
    await settle(20)
    first.source.eraseChat("b")
    unlist(first.store, "b")
    await settle(20)
    expect(textIn(first.store, "b")).toBeUndefined()
    expect([...disk.keys()]).toEqual(["c"])

    const source = fakeSource(listWithout("c"))
    source.eraseChat("c")
    const { store } = await opened(disk, { source })
    expect(textIn(store, "c")).toBeUndefined()
    expect(disk.size).toBe(0)
  })

  it("[DRAFTKEEP-005|unit|unlisted-is-not-gone] keeps the draft of a chat the first list does not name, and of one nobody could ask about", async () => {
    const disk: Disk = new Map()
    const first = await opened(disk)
    first.store.dispatch(setComposerText({ sessionId: "c", text: "about c" }))
    await settle(20)

    const partial = await opened(new Map(disk), { source: fakeSource(listWithout("c")) })
    expect(textIn(partial.store, "c")).toBe("about c")
    const c = testIndex().sessions.find((session) => session.id === "c")
    if (!c) throw new Error("The index lists c")
    partial.source.emit({ kind: "session", session: c })
    expect(textIn(partial.store, "c")).toBe("about c")

    const source = fakeSource(listWithout("c"))
    source.refuse("chatFate", "unavailable")
    const unasked = await opened(disk, { source })
    expect(textIn(unasked.store, "c")).toBe("about c")
    expect(disk.get("c")?.text).toBe("about c")
  })

  it("[DRAFTKEEP-005|unit|unlisted-while-open] keeps the words of a chat that leaves the list of an open window, and forgets them once its gateway says deleted", async () => {
    const disk: Disk = new Map()
    const { store, source } = await opened(disk)
    source.hold("send")
    store.dispatch(setComposerText({ sessionId: "c", text: "on its way" }))
    void send(store, "c")
    store.dispatch(setComposerText({ sessionId: "c", text: "about c" }))
    await settle(20)
    const [messageId] = outboxOf(store, "c").map((message) => message.id)
    unlist(store, "c")
    await settle(20)
    expect(store.getState().workspace.sessions.c).toBeUndefined()
    expect(source.calls).toContainEqual(["chatFate", "c"])
    expect(textIn(store, "c")).toBe("about c")
    expect(disk.get("c")).toMatchObject({ text: "about c", unsent: [{ id: messageId }] })

    await source.release("send")
    await settle(20)
    expect(outboxOf(store, "c")).toMatchObject([{ id: messageId }])
    expect(outboxOf(store, "c")[0]).not.toHaveProperty("delivery")
    expect(disk.get("c")).toMatchObject({ text: "about c", unsent: [] })

    source.eraseChat("c")
    unlist(store, "c", 10)
    await settle(20)
    expect(textIn(store, "c")).toBeUndefined()
    expect(disk.size).toBe(0)
  })

  it("[DRAFTKEEP-005|unit|old-answer-ignored] ignores an answer about a chat from before it left the list again", async () => {
    const disk: Disk = new Map()
    const { store, source } = await opened(disk)
    store.dispatch(setComposerText({ sessionId: "c", text: "about c" }))
    const answers: ((fate: "kept" | "deleted") => void)[] = []
    source.chatFate = () => new Promise((resolve) => void answers.push(resolve))
    unlist(store, "c")
    await settle(20)
    unlist(store, "c", 10)
    await settle(20)
    expect(answers).toHaveLength(2)
    answers[0]?.("kept")
    await settle(20)
    expect(store.getState().workspace.returnedDrafts.c?.isHere).toBe(false)
    answers[1]?.("deleted")
    await settle(20)
    expect(textIn(store, "c")).toBeUndefined()
    expect(disk.size).toBe(0)
  })

  it("[DRAFTKEEP-006|unit|words-move-with-the-gateway] moves words to the chat's new name, and never from under the person", async () => {
    const { store } = await opened(new Map())
    store.dispatch(openSession({ sessionId: "b" }))
    store.dispatch(setComposerText({ sessionId: "b", text: "in sight" }))
    store.dispatch(setComposerText({ sessionId: "c", text: "for you" }))
    store.dispatch(addComposerQuote({ sessionId: "c", quote: "a line", comment: "" }))
    store.dispatch(setComposerText({ sessionId: "d", text: "gone" }))
    unlist(store, "c")
    unlist(store, "d")
    const back = qualifyEntityId("gw", "c")
    const change = {
      moved: [
        { id: "c", gatewayId: "gw" },
        { id: "b", gatewayId: "gw" },
      ],
      gone: ["d"],
    }
    for (let at = 0; at < 2; at++) store.dispatch(workspaceActions.draftsRehomed(change))
    expect(textIn(store, "b")).toBe("in sight")
    expect(textIn(store, qualifyEntityId("gw", "b"))).toBeUndefined()
    expect(textIn(store, "c")).toBeUndefined()
    expect(textIn(store, back)).toBe("for you")
    expect(store.getState().workspace.composerQuotes[back]).toHaveLength(1)
    expect(textIn(store, "d")).toBeUndefined()
  })

  it("[DRAFTKEEP-005|unit|side-chat-over-restarts] keeps a side chat's draft over restarts that never open its chat", async () => {
    const side: KeptDraft = {
      sessionId: "side-of-b",
      messageId: "m",
      sideOf: "b",
      text: "aside",
      images: [],
      quotes: [],
      unsent: [],
    }
    const disk: Disk = new Map([[side.sessionId, side]])
    for (let restart = 0; restart < 3; restart++) {
      const { store } = await opened(disk)
      expect(textIn(store, side.sessionId)).toBe("aside")
      expect(disk.get(side.sessionId)).toMatchObject({ text: "aside", sideOf: "b" })
    }
  })

  it("[DRAFTKEEP-004|unit|access-not-raised] never changes the access of a chat whose first message did arrive", async () => {
    const disk: Disk = new Map()
    const first = await opened(disk)
    first.source.hold("send")
    first.store.dispatch(newSession({ channelId: "empty" }))
    const [draftId] = shown(first.store).slice(-1)
    first.store.dispatch(
      chooseAccess({ sessionId: draftId, mode: "full", initiator: "person" }),
    )
    first.store.dispatch(setComposerText({ sessionId: draftId, text: "go" }))
    void send(first.store, draftId)
    await settle(20)
    const messageId = outboxOf(first.store, draftId)[0]?.id ?? ""

    const { store, source } = await opened(new Map(disk))
    const arrived = summary(draftId, "empty", 500)
    const held = {
      ...emptyTranscript(draftId),
      revision: 1,
      access: { mode: "ask" as const, modes: ["ask", "auto", "full"] as const },
      messages: [{ id: messageId, role: "user" as const, at: 1, parts: [] }],
    }
    source.emit({ kind: "session", session: arrived })
    store.dispatch(
      workspaceActions.updateReceived({ update: { kind: "session", session: arrived } }),
    )
    store.dispatch(workspaceActions.transcriptLoaded({ transcript: held }))
    await settle(20)
    expect(source.calls.filter(([method]) => method === "setAccess")).toEqual([])
    expect(store.getState().workspace.accessChoices[draftId]).toBeUndefined()
  })

  it("[DRAFTKEEP-001|unit|draft-of-a-deleted-project] offers the draft of a deleted project in the default one", async () => {
    const kept: KeptDraft = {
      sessionId: "draft-1",
      messageId: "m",
      text: "homeless words",
      images: [],
      quotes: [],
      unsent: [],
      draft: { id: "draft-1", channelId: "deleted-project" },
    }
    const index = testIndex()
    const { store } = await opened(new Map([[kept.sessionId, kept]]), {
      source: fakeSource({
        ...index,
        channels: [
          ...index.channels,
          {
            id: DEFAULT_CHANNEL_ID,
            name: "Chats",
            sectionId: "starred",
            private: false,
            topic: "",
          },
        ],
      }),
    })
    store.dispatch(newSession({ channelId: DEFAULT_CHANNEL_ID }))
    expect(shown(store)).toContain(kept.sessionId)
    expect(store.getState().workspace.drafts[kept.sessionId]?.channelId).toBe(
      DEFAULT_CHANNEL_ID,
    )
    expect(textIn(store, kept.sessionId)).toBe("homeless words")
  })

  it("[DRAFTKEEP-004|unit|file-not-kept] does not send a message again without a file this device could not keep", async () => {
    const message: TurnMessage = {
      id: "m",
      role: "user",
      at: 1,
      parts: [{ kind: "text", text: "look at this" }],
      localImages: [lostPicture],
      delivery: { state: "sending" },
    }
    const kept: KeptDraft = {
      sessionId: "b",
      text: "",
      images: [],
      quotes: [],
      unsent: [message],
    }
    const { store } = await opened(new Map([["b", kept]]))
    const [row] = outboxOf(store, "b")
    expect(row?.delivery?.state === "failed" && resendable(row.delivery)).toBe(false)
    expect(row?.delivery).toMatchObject({ diagnostic: { code: "file_not_kept" } })
    store.dispatch(setComposerText({ sessionId: "b", text: "next draft" }))
    store.dispatch(discardUnsent({ sessionId: "b", messageId: "m" }))
    expect(textIn(store, "b")).toBe("look at this\nnext draft")
    expect(store.getState().workspace.composerImages.b).toEqual([lostPicture])
  })

  it("[DRAFTKEEP-004|unit|draft-file-not-kept] shows which file of a draft was not kept, and does not send without it", async () => {
    const kept: KeptDraft = {
      sessionId: "b",
      messageId: "m",
      text: "",
      images: [lostPicture],
      quotes: [],
      unsent: [],
    }
    const disk: Disk = new Map([["b", kept]])
    const { store, source } = await opened(disk)
    expect(store.getState().workspace.composerImages.b).toEqual([lostPicture])
    expect(disk.size).toBe(1)
    const answer = await store.dispatch(
      sendMessage({
        initiator: "person",
        sessionId: "b",
        selection: { draft: undefined, imageIds: [lostPicture.id] },
      }),
    )
    expect(answer).toBe("not-asked")
    expect(sentIds(source)).toEqual([])
  })

  it("[DRAFTKEEP-003|unit|joined-text-leaves] takes joined text out again when its message turns out to have arrived", async () => {
    const kept: KeptDraft = {
      sessionId: "b",
      messageId: "m",
      text: "already sent",
      images: [],
      quotes: [],
      unsent: [],
    }
    let release = () => {}
    const read = new Promise<void>((resolve) => (release = resolve))
    const source = fakeSource()
    arrives(source, "b", "m")
    const { store } = await opened(new Map([["b", kept]]), { read, source })
    store.dispatch(setComposerText({ sessionId: "b", text: "typed" }))
    release()
    await settle(20)
    expect(textIn(store, "b")).toBe("already sent\ntyped")
    store.dispatch(openSession({ sessionId: "b" }))
    await settle(20)
    expect(textIn(store, "b")).toBe("typed")
  })

  it("[DRAFTKEEP-001|unit|image-let-go] lets go of a returned image whose chat was deleted before the read", async () => {
    const revoked: string[] = []
    vi.spyOn(URL, "revokeObjectURL").mockImplementation((url) => void revoked.push(url))
    const kept: KeptDraft = {
      sessionId: "b",
      text: "",
      images: [picture],
      quotes: [],
      unsent: [],
    }
    let release = () => {}
    const read = new Promise<void>((resolve) => (release = resolve))
    const { store, source } = await opened(new Map([["b", kept]]), { read })
    source.eraseChat("b")
    unlist(store, "b")
    release()
    await settle(20)
    expect(store.getState().workspace.composerImages.b).toBeUndefined()
    expect(revoked).toEqual(["blob:a"])
  })
})
