import { afterEach, describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import type { ChannelSource, OutgoingMessage } from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import { baseAfterRestart, type ProjectBranches } from "../../model/chat-base"
import {
  fakeSource,
  keptFilter,
  listCatalog,
  outboxOf,
  roomyGrid,
  settle,
  shown,
} from "../../testing"
import { chooseBase, readBranches } from "./base-commands"
import { loadWorkspace, newSession, resendMessage, sendMessage } from "./commands"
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
    channels: { branches } as unknown as ChannelSource,
  })
  listCatalog(store)
  await store.dispatch(loadWorkspace())
  store.dispatch(newSession({ channelId: "empty" }))
  const [sessionId] = shown(store).slice(-1)
  const usually = (own: boolean) =>
    store.dispatch(workspaceActions.startsInOwnWorktreeSet({ own }))
  usually(true)
  return {
    store,
    source,
    sessionId,
    usually,
    read: () => store.dispatch(readBranches("empty")),
    from: () => selectBaseFrom(store.getState(), sessionId),
    isOpen: () => selectBaseIsOpen(store.getState(), sessionId),
    held: () => store.getState().workspace.baseChoices[sessionId],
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

  it("[BASECHOICE-008|unit|the-setting-changes-meanwhile] uses the setting as it is once the branches are read", async () => {
    let answer = (_branches: ProjectBranches) => {}
    const chat = await newChat(() => new Promise((resolve) => (answer = resolve)))
    const sent = chat.send()
    await settle()
    chat.usually(false)
    answer(on("main"))
    await sent
    expect(chat.bases()).toEqual([undefined])
  })

  it("[BASECHOICE-008|unit|branches-not-read] keeps the message when the branches can't be read, and reads them again with it", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {})
    let isUp = false
    const chat = await newChat(async () => {
      if (!isUp) throw new Error("disconnected")
      return on("main")
    })
    expect(await chat.send()).toBe("not-asked")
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

  it("[BASECHOICE-008|unit|restart-before-it-was-asked] stays open after a restart while the branches were not read", async () => {
    const chat = await newChat(() => new Promise(() => {}))
    void chat.send()
    await settle()
    const held = chat.held()
    expect(held).toMatchObject({ unread: true })
    expect(baseAfterRestart(held, "empty", true)).toBe(held)
  })
})
