import { afterEach, describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import type { ChannelSource, OutgoingMessage } from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import type { ProjectBranches } from "../../model/chat-base"
import {
  fakeSource,
  keptFilter,
  listCatalog,
  outboxOf,
  roomyGrid,
  settle,
  shown,
  silentChatActs,
} from "../../testing"
import { chooseBase, readBranches, startInOwnWorktree } from "./base-commands"
import {
  loadWorkspace,
  newSession,
  resendMessage,
  sendMessage,
  sendOrKeep,
} from "./commands"
import { selectBaseFrom, selectBaseIsOpen } from "./selectors"
import { workspaceActions } from "./slice"

afterEach(() => vi.restoreAllMocks())

const on = (current: string): ProjectBranches => ({
  items: ["older", "main"],
  current,
  whole: true,
})

async function newChat(branches: NonNullable<ChannelSource["branches"]>) {
  const source = fakeSource()
  const store = makeDesktopStore({
    workspace: source,
    now: () => 1000,
    newId: () => crypto.randomUUID(),
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    channels: { branches } as unknown as ChannelSource,
  })
  listCatalog(store)
  await store.dispatch(loadWorkspace())
  store.dispatch(newSession({ channelId: "empty" }))
  const [sessionId] = shown(store).slice(-1)
  const usually = (own: boolean) => store.dispatch(startInOwnWorktree(own))
  usually(true)
  return {
    store,
    source,
    sessionId,
    usually,
    read: () => store.dispatch(readBranches("empty")),
    from: () => selectBaseFrom(store.getState(), sessionId),
    isOpen: () => selectBaseIsOpen(store.getState(), sessionId),
    send: (text = "hello") =>
      store.dispatch(sendMessage({ initiator: "person", sessionId, text })),
    failed: () => outboxOf(store, sessionId)[0],
    bases: () =>
      source.calls.flatMap(([method, message]) =>
        method === "send" ? [(message as OutgoingMessage).start?.base] : [],
      ),
  }
}

describe("the place new chats usually work in", () => {
  it("[BASECHOICE-007|unit|starts-in-the-usual-place] starts from the branch the project's folder is on", async () => {
    const chat = await newChat(async () => on("main"))
    await chat.read()
    expect(chat.from()).toBe("main")
    expect(chat.isOpen()).toBe(true)
    expect(await chat.send()).toBe("sent")
    expect(chat.bases()).toEqual([{ branch: "main", ownCopy: true }])
  })

  it("[BASECHOICE-007|unit|a-pick-stays] keeps what the person picked for one chat", async () => {
    const chat = await newChat(async () => on("main"))
    await chat.read()
    chat.store.dispatch(chooseBase({ sessionId: chat.sessionId }))
    expect(chat.from()).toBeUndefined()
    await chat.read()
    chat.usually(false)
    chat.usually(true)
    expect(chat.from()).toBeUndefined()
    await chat.send()
    expect(chat.bases()).toEqual([undefined])
  })

  it("[BASECHOICE-007|unit|a-pick-stays] keeps a pick of the place that was shown already", async () => {
    const chat = await newChat(async () => on("main"))
    await chat.read()
    chat.store.dispatch(chooseBase({ sessionId: chat.sessionId, from: "main" }))
    chat.usually(false)
    expect(chat.from()).toBe("main")
    await chat.send()
    expect(chat.bases()).toEqual([{ branch: "main", ownCopy: true }])
  })

  it("[BASECHOICE-007|unit|follows-a-change] follows the setting and the folder's branch until the first message", async () => {
    let current = "main"
    const chat = await newChat(async () => on(current))
    await chat.read()
    chat.usually(false)
    expect(chat.from()).toBeUndefined()
    chat.usually(true)
    current = "older"
    await chat.read()
    expect(chat.from()).toBe("older")
    chat.source.refuse("send", "unavailable")
    await chat.send()
    current = "main"
    await chat.read()
    chat.usually(false)
    expect(chat.from()).toBe("older")
    expect(chat.isOpen()).toBe(false)
  })

  it.each([
    ["no repository", null],
    ["no branch yet", { items: [], whole: true }],
    ["a folder on no branch", { items: ["older", "main"], whole: true }],
  ])(
    "[BASECHOICE-007|unit|where-it-does-not-apply] works in the folder of a project with %s",
    async (_what, branches) => {
      const chat = await newChat(async () => branches)
      expect(await chat.send()).toBe("sent")
      expect(chat.bases()).toEqual([undefined])
    },
  )

  it("[BASECHOICE-007|unit|where-it-does-not-apply] works in the folder on an organization's gateway, and reads no branches for it", async () => {
    const branches = vi.fn(async () => on("main"))
    const chat = await newChat(branches)
    const { activeGatewayId } = chat.store.getState().workspace
    chat.store.dispatch(
      workspaceActions.gatewaysUpdated({
        gateways: [
          {
            gatewayId: "local",
            label: "Acme",
            url: "",
            isLocal: true,
            status: "ready",
            isOrganization: true,
            updatedAtMs: 0,
          },
        ],
        activeGatewayId,
      } as never),
    )
    await chat.send()
    expect(chat.bases()).toEqual([undefined])
    expect(branches).not.toHaveBeenCalled()
  })

  it("[BASECHOICE-008|unit|waits-for-the-branches] asks for no chat before the branches are read", async () => {
    let answer = (_branches: ProjectBranches) => {}
    const chat = await newChat(() => new Promise((resolve) => (answer = resolve)))
    const sent = chat.send()
    await settle()
    expect(chat.bases()).toEqual([])
    expect(chat.isOpen()).toBe(false)
    answer(on("main"))
    expect(await sent).toBe("sent")
    expect(chat.bases()).toEqual([{ branch: "main", ownCopy: true }])
  })

  it("[BASECHOICE-008|unit|the-setting-changes-meanwhile] goes at once when the setting no longer needs the branches", async () => {
    let answer = (_branches: ProjectBranches) => {}
    const chat = await newChat(() => new Promise((resolve) => (answer = resolve)))
    const sent = chat.send()
    await settle()
    chat.usually(false)
    void chat.send("second")
    expect(await sent).toBe("sent")
    await settle()
    const texts = chat.source.calls.flatMap(([method, message]) =>
      method === "send" ? [(message as OutgoingMessage).text] : [],
    )
    expect(texts).toEqual(["hello", "second"])
    expect(chat.bases()[0]).toBeUndefined()
    answer(on("main"))
  })

  it("[BASECHOICE-008|unit|the-setting-changes-meanwhile] goes on waiting when the setting is changed and changed back", async () => {
    let answer = (_branches: ProjectBranches) => {}
    const chat = await newChat(() => new Promise((resolve) => (answer = resolve)))
    const sent = chat.send()
    await settle()
    chat.usually(false)
    chat.usually(true)
    await settle()
    expect(chat.failed()?.delivery).toMatchObject({ state: "sending" })
    answer(on("main"))
    expect(await sent).toBe("sent")
    expect(chat.bases()).toEqual([{ branch: "main", ownCopy: true }])
  })

  it("[BASECHOICE-008|unit|branches-not-read] keeps the message when the branches can't be read, and reads them again with it", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {})
    let isUp = false
    const chat = await newChat(async () => {
      if (!isUp) throw new Error("disconnected")
      return on("main")
    })
    expect(await chat.send()).toBe("refused")
    expect(chat.bases()).toEqual([])
    expect(chat.failed()?.delivery).toMatchObject({
      state: "failed",
      diagnostic: { code: "branches_unread" },
    })
    expect(chat.isOpen()).toBe(true)
    isUp = true
    const { sessionId } = chat
    const messageId = chat.failed()?.id ?? ""
    await chat.store.dispatch(
      resendMessage({ initiator: "person", sessionId, messageId }),
    )
    expect(chat.bases()).toEqual([{ branch: "main", ownCopy: true }])
  })

  it("[BASECHOICE-008|unit|branches-not-read] leaves the text in one place when the branches can't be read", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {})
    const chat = await newChat(() => Promise.reject(new Error("disconnected")))
    chat.store.dispatch(sendOrKeep(chat.sessionId, "from a project page"))
    await settle()
    expect(chat.failed()?.delivery).toMatchObject({ state: "failed" })
    const { composerText } = chat.store.getState().workspace
    expect(composerText[chat.sessionId]).toBeUndefined()
  })

  it.each([
    ["another read answered", false],
    ["the setting changed", true],
  ])(
    "[BASECHOICE-008|unit|another-read-answers] sends the message when its own read fails but %s",
    async (_what, changes) => {
      vi.spyOn(console, "warn").mockImplementation(() => {})
      const reads: { answer: (b: ProjectBranches) => void; fail: () => void }[] = []
      const chat = await newChat(
        () =>
          new Promise((answer, reject) =>
            reads.push({ answer, fail: () => reject(new Error("disconnected")) }),
          ),
      )
      void chat.read()
      const sent = chat.send()
      await settle()
      expect(reads).toHaveLength(2)
      if (changes) chat.usually(false)
      else reads[0]?.answer(on("main"))
      reads[1]?.fail()
      expect(await sent).toBe("sent")
      expect(chat.bases()).toEqual([
        changes ? undefined : { branch: "main", ownCopy: true },
      ])
    },
  )

  it("[BASECHOICE-008|unit|sent-in-order] sends two first messages in the order they were written", async () => {
    const answers: ((branches: ProjectBranches) => void)[] = []
    const chat = await newChat(() => new Promise((resolve) => answers.push(resolve)))
    const sent = [chat.send("one"), chat.send("two")]
    await settle()
    void chat.read()
    await settle()
    expect(answers).toHaveLength(2)
    answers[1]?.(on("main"))
    await Promise.all([...sent, chat.send("three")])
    const texts = chat.source.calls.flatMap(([method, message]) =>
      method === "send" ? [(message as OutgoingMessage).text] : [],
    )
    expect(texts).toEqual(["one", "two", "three"])
  })

  it("[BASECHOICE-008|unit|a-later-read-fails] goes on from the last branch it read", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {})
    let isUp = true
    const chat = await newChat(async () => {
      if (!isUp) throw new Error("disconnected")
      return on("main")
    })
    await chat.read()
    isUp = false
    await chat.read()
    expect(chat.from()).toBe("main")
    await chat.send()
    expect(chat.bases()).toEqual([{ branch: "main", ownCopy: true }])
  })
})
