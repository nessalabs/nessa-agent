import { describe, expect, it } from "vitest"
import type { OutgoingMessage } from "../../application/ports"
import { baseChoiceOf } from "../../application/usecases/chat-base"
import type { FailureDiagnostic } from "../../model/failure"
import { ready, settle, shown, testIndex } from "../../testing"
import { chooseBase } from "./base-commands"
import { workspaceActions } from "./slice"
import { newSession, resendMessage, sendMessage, setComposerText } from "./commands"
import { selectBaseFrom, selectBaseIsOpen, selectBaseProject } from "./selectors"

async function newChat() {
  const { store, source } = await ready()
  store.dispatch(newSession({ channelId: "empty" }))
  const [sessionId] = shown(store).slice(-1)
  const from = () => selectBaseFrom(store.getState(), sessionId)
  const isOpen = () => selectBaseIsOpen(store.getState(), sessionId)
  const choose = (branch?: string) =>
    store.dispatch(
      chooseBase({ sessionId, ...(branch === undefined ? {} : { from: branch }) }),
    )
  const send = () => {
    store.dispatch(setComposerText({ sessionId, text: "hello" }))
    const draft = store.getState().workspace.composerText[sessionId]
    return store.dispatch(
      sendMessage({ initiator: "person", sessionId, selection: { draft } }),
    )
  }
  const failed = () => store.getState().workspace.outbox[sessionId]?.[0]
  const again = () =>
    store.dispatch(
      resendMessage({ initiator: "person", sessionId, messageId: failed()?.id ?? "" }),
    )
  const starts = () =>
    source.calls.flatMap(([method, message]) =>
      method === "send" ? [(message as OutgoingMessage).start] : [],
    )
  const byItself = (on: boolean) =>
    store.dispatch(workspaceActions.startsByItselfSet({ byItself: on }))
  const project = () => selectBaseProject(store.getState(), sessionId)
  return {
    byItself,
    project,
    store,
    sessionId,
    source,
    from,
    isOpen,
    choose,
    send,
    again,
    starts,
    failed,
  }
}

it("[BASECHOICE-004|unit|another-project] goes back to the usual place when the chat moves to another project", async () => {
  const { store } = await ready()
  store.dispatch(newSession({ channelId: "empty" }))
  const [sessionId] = shown(store).slice(-1)
  store.dispatch(chooseBase({ sessionId, from: "older" }))
  const { workspace } = store.getState()
  const draft = workspace.drafts[sessionId]
  if (!draft) throw new Error("no draft")
  const [other] = workspace.channels.filter(({ id }) => id !== "empty")
  const moved = {
    ...workspace,
    drafts: { ...workspace.drafts, [sessionId]: { ...draft, channelId: other.id } },
  }
  expect(baseChoiceOf(workspace, sessionId)?.from).toBe("older")
  expect(baseChoiceOf(moved, sessionId)).toEqual({ channelId: other.id, state: "open" })
  const usual = { ...moved, startsInOwnWorktree: true }
  expect(baseChoiceOf(usual, sessionId)).toMatchObject({
    channelId: other.id,
    unread: true,
  })
})

it("[BASECHOICE-003|unit|project-joined] keeps the place and its lock when the chat's project joins another one", async () => {
  const chat = await newChat()
  chat.choose("older")
  chat.source.refuse("send", "unavailable")
  await chat.send()
  const { store } = chat
  const index = testIndex()
  const [root] = index.channels
  if (!root) throw new Error("no projects")
  store.dispatch(
    workspaceActions.indexLoaded({
      index: {
        ...index,
        channels: index.channels.map((channel) =>
          channel === root
            ? {
                ...channel,
                places: { home: root.id, on: { local: root.id, box: "empty" } },
              }
            : channel,
        ),
      },
      draftId: "unused",
      read: "joined",
    }),
  )
  expect(store.getState().workspace.sessions[chat.sessionId]?.channelId).toBe(root.id)
  expect(chat.from()).toBe("older")
  expect(chat.isOpen()).toBe(false)
})

const refusal = (code: string): FailureDiagnostic => ({ code, message: code })

describe("where a new chat works", () => {
  it("[BASECHOICE-002|unit|own-worktree-is-sent] sends the branch and its own worktree with the first message", async () => {
    const chat = await newChat()
    chat.choose("older")
    expect(await chat.send()).toBe("sent")
    expect(chat.starts()).toMatchObject([{ base: { branch: "older", ownCopy: true } }])
  })

  it("[BASECHOICE-002|unit|project-folder-sends-nothing] names no place for the project's folder", async () => {
    const chat = await newChat()
    chat.choose("older")
    chat.choose()
    await chat.send()
    expect(chat.starts()).toHaveLength(1)
    expect(chat.starts()[0]).not.toHaveProperty("base")
  })

  it("[BASECHOICE-006|unit|left-to-the-gateway] leaves the place to the gateway while it is on", async () => {
    const chat = await newChat()
    chat.byItself(true)
    expect(await chat.send()).toBe("sent")
    expect(chat.starts()).toMatchObject([{ base: { ownCopy: true } }])
    expect(chat.starts()[0]?.base).not.toHaveProperty("branch")
    const chosen = await newChat()
    chosen.choose("older")
    chosen.byItself(true)
    await chosen.send()
    expect(chosen.starts()).toMatchObject([{ base: { branch: "older" } }])
  })

  it.each([true, false])(
    "[BASECHOICE-006|unit|later-tries-ask-the-same] asks the same again after no answer, whatever the mode is by then",
    async (first) => {
      const chat = await newChat()
      chat.byItself(first)
      chat.source.refuse("send", "unavailable")
      await chat.send()
      chat.byItself(!first)
      expect(chat.isOpen()).toBe(false)
      expect(chat.project() === undefined).toBe(first)
      chat.source.refuse("send", undefined)
      await chat.again()
      const [one, two] = chat.starts().map((start) => start?.base)
      expect(one).toEqual(first ? { ownCopy: true } : undefined)
      expect(two).toEqual(one)
    },
  )

  it("[BASECHOICE-006|unit|refused-asks-anew] asks what the mode says after the gateway refused the place", async () => {
    const chat = await newChat()
    chat.byItself(true)
    chat.source.refuse("send", "unavailable", refusal("own_copy_not_made"))
    await chat.send()
    expect(chat.failed()?.delivery).toMatchObject({
      diagnostic: { code: "earlier_try_in_the_way" },
    })
    chat.byItself(false)
    expect(chat.project()).toBe("empty")
    chat.source.refuse("send", undefined)
    await chat.again()
    expect(chat.starts().at(-1)).not.toHaveProperty("base")
  })

  it("[BASECHOICE-003|unit|held-while-asked] keeps the place while the first message is on its way", async () => {
    const chat = await newChat()
    chat.choose("older")
    chat.source.hold("send")
    const sent = chat.send()
    await settle()
    expect(chat.isOpen()).toBe(false)
    chat.choose("main")
    expect(chat.from()).toBe("older")
    await chat.source.release("send")
    expect(await sent).toBe("sent")
  })

  it("[BASECHOICE-003|unit|another-message-on-its-way] stays closed after a refusal while another message is on its way", async () => {
    const chat = await newChat()
    chat.byItself(true)
    chat.source.hold("send")
    void chat.send()
    void chat.send()
    await settle()
    const [first, second] = chat.store.getState().workspace.outbox[chat.sessionId] ?? []
    if (!first || !second) throw new Error("two messages are on their way")
    const { sessionId } = chat
    chat.store.dispatch(workspaceActions.baseRefused({ sessionId, messageId: first.id }))
    chat.byItself(false)
    void chat.send()
    await settle()
    const bases = chat.starts().map((start) => start?.base)
    expect(bases.length).toBeGreaterThan(1)
    expect(new Set(bases.map((base) => JSON.stringify(base)))).toHaveLength(1)
  })

  it.each([
    "not_a_repository",
    "branch_not_found",
    "own_copy_not_made",
    "environment_not_configured",
  ])(
    "[BASECHOICE-003|unit|refused-opens-again] opens the choice again when the gateway refuses it as %s",
    async (code) => {
      const chat = await newChat()
      chat.choose("gone")
      chat.source.refuse("send", "unavailable", refusal(code))
      await chat.send()
      expect(chat.isOpen()).toBe(true)
      expect(chat.failed()?.delivery).toMatchObject({ state: "failed" })
      chat.choose("main")
      chat.source.refuse("send", undefined)
      expect(await chat.again()).toBe("sent")
      expect(chat.starts().at(-1)).toMatchObject({ base: { branch: "main" } })
    },
  )

  it("[BASECHOICE-005|unit|earlier-worktree-in-the-way] says an earlier worktree is in the way of a chat in the project's folder", async () => {
    const chat = await newChat()
    chat.source.refuse("send", "unavailable", refusal("own_copy_not_made"))
    await chat.send()
    expect(chat.isOpen()).toBe(true)
    expect(chat.failed()?.delivery).toMatchObject({
      state: "failed",
      diagnostic: { code: "earlier_try_in_the_way" },
    })
  })

  it("[BASECHOICE-003|unit|no-answer-keeps-the-place] keeps the place after no answer, also after a later refusal", async () => {
    const chat = await newChat()
    chat.choose("older")
    chat.source.refuse("send", "unavailable")
    await chat.send()
    expect(chat.isOpen()).toBe(false)
    chat.source.refuse("send", "unavailable", refusal("branch_not_found"))
    await chat.again()
    expect(chat.isOpen()).toBe(false)
    chat.choose("main")
    chat.source.refuse("send", undefined)
    await chat.again()
    expect(chat.starts().at(-1)).toMatchObject({ base: { branch: "older" } })
  })
})
