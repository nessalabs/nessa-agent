import { executionTargets } from "@nessa/client/internal"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { createMessageEdits, quoteContent, type AgentView } from "../conversation"
import type { ConversationEffects } from "../conversation/application/ports"
import { scenarioEffects } from "../conversation/adapters/scenario/effects"
import {
  bindConversation,
  controlConversation,
  sendDraft,
  setDraft,
} from "../conversation/adapters/store/slice"
import { makeStore } from "../store"
import { createDependencies } from "./dependencies"
import { startPanelPages } from "./panel-pages"

type Keep = { number: number; copy: string }

const host = vi.hoisted(() => ({
  copy: null as string | null,
  begin: undefined as undefined | (() => Promise<unknown>),
  draw: vi.fn<(page: { mount: number; copy: string }) => Promise<void>>(),
  gone: vi.fn(async () => {}),
  isBack: vi.fn(async () => {}),
  keep: vi.fn<(from: number, number: number, copy: string) => Promise<void>>(),
}))
vi.mock("../host", async (original) => ({
  ...(await original<object>()),
  onPanelAsk: async () => () => {},
  panelAnswers: async () => {},
  beginPanelWatch: () =>
    host.begin?.() ?? Promise.resolve({ window: 1, copy: host.copy, stopped: [] }),
  panelPageDraw: host.draw,
  panelPageGone: host.gone,
  panelWorkIsBack: host.isBack,
  keepPanelWork: host.keep,
  panelPageTry: async () => {},
}))

const textContent = (text: string) => [{ type: "text" as const, text }]

const chat = "00000000-0000-4000-8000-000000000001"
const view: AgentView = {
  viewId: "0123456789abcdef0123456789abcdef",
  version: "1.0",
  state: "open",
  kind: "message",
  message: { to: "Mia", text: "Late." },
  fallback: "A message.",
}
const soon = () => new Promise((resolve) => setTimeout(resolve))

function panel(overrides: Partial<ConversationEffects> = {}) {
  const echo = scenarioEffects("echo")
  const submit = vi.fn(echo.submit)
  const stop = vi.fn<ConversationEffects["stop"]>(async () => {})
  const effects = { ...echo, submit, stop, ...overrides }
  const store = makeStore(createDependencies({ conversation: effects }))
  return { store, edits: createMessageEdits(), submit, stop }
}

let kept: Keep[]
beforeEach(() => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  host.copy = null
  host.begin = undefined
  kept = []
  host.draw.mockReset().mockResolvedValue()
  host.gone.mockClear()
  host.isBack.mockClear()
  host.keep.mockReset().mockImplementation(async (_, number, copy) => {
    kept.push({ number, copy })
  })
})
afterEach(() => {
  vi.restoreAllMocks()
  vi.useRealTimers()
})

it("hands over the work before the page and every change after it, until the page leaves (PANELWATCH-001)", async () => {
  const { store, edits } = panel()
  const live = await startPanelPages(store, edits)
  store.dispatch(setDraft({ draft: textContent("before") }))
  await soon()
  expect(kept).toEqual([])
  live.open("a")
  await soon()
  expect(host.draw.mock.calls[0]?.[0].copy).toContain("before")
  store.dispatch(setDraft({ draft: textContent("after") }))
  edits.type(view, "Ten minutes late.")
  await soon()
  expect(kept.at(-1)?.copy).toContain("after")
  expect(kept.at(-1)?.copy).toContain("Ten minutes late.")
  expect(kept.map(({ number }) => number)).toEqual(
    [...kept.map(({ number }) => number)].sort((a, b) => a - b),
  )
  live.left(1)
  const before = kept.length
  store.dispatch(setDraft({ draft: textContent("later") }))
  await soon()
  expect(host.gone).toHaveBeenCalledWith(1, 1, kept.at(-1)?.number)
  expect(kept).toHaveLength(before)
})

it.each([false, true])(
  "gives back typed words, changed cards and a message on its way, sent once, stopped if asked: %s (PANELWATCH-002)",
  async (isStopped) => {
    const old = panel({ submit: () => new Promise(() => {}) })
    old.store.dispatch(bindConversation({ id: "c0", serverId: chat }))
    const live = await startPanelPages(old.store, old.edits)
    live.open("a")
    await soon()
    old.edits.type(view, "Ten minutes late.")
    old.store.dispatch(
      setDraft({
        id: "c0",
        draft: quoteContent([{ quote: "the cache", comment: "why?" }]),
      }),
    )
    void old.store.dispatch(
      sendDraft({ id: "c0", content: textContent("on its way"), connected: true }),
    )
    await soon()
    const sent = () => {
      const turn = old.store
        .getState()
        .conversation.conversations[0]?.turns.find((each) => each.from === "user")
      if (turn?.from !== "user" || !turn.turnId) throw new Error("nothing was sent")
      return turn
    }
    if (isStopped) {
      const [target] = executionTargets({
        sessionId: chat,
        messages: [{ turnId: sent().turnId ?? "" }],
        pending: [],
      })
      if (target)
        await old.store.dispatch(
          controlConversation({ id: "c0", control: { kind: "stop", target } }),
        )
    }
    old.store.dispatch(setDraft({ draft: textContent("half a thought") }))
    await soon()

    host.copy = kept.at(-1)?.copy ?? null
    const next = panel()
    await startPanelPages(next.store, next.edits)
    const [back] = next.store.getState().conversation.conversations
    if (!back) throw new Error("no chat came back")
    expect(host.isBack).toHaveBeenCalledWith(1)
    expect(back.draft).toEqual(textContent("half a thought"))
    expect(next.edits.of(view.viewId)?.text).toBe("Ten minutes late.")
    const [waiting] = back.turns
    expect(waiting).toMatchObject({ receipt: "unknown", turnId: sent().turnId })

    const [target] = executionTargets({
      sessionId: chat,
      messages: [{ turnId: sent().turnId ?? "" }],
      pending: [],
    })
    if (!target) throw new Error("no target")
    await next.store.dispatch(
      controlConversation({ id: back.id, control: { kind: "retry", target } }),
    )
    await next.store.dispatch(
      controlConversation({ id: back.id, control: { kind: "retry", target } }),
    )
    expect(next.submit).toHaveBeenCalledTimes(1)
    expect(next.submit.mock.calls[0]?.[0]).toMatchObject({
      turnId: sent().turnId,
      requestId: sent().actionId,
      text: "<chat-quote>\n> the cache\n\nwhy?\n</chat-quote>\n\non its way",
    })
    expect(next.stop).toHaveBeenCalledTimes(isStopped ? 1 : 0)
  },
)

it("takes the page away and says why once the words are too many to keep (PANELWATCH-001)", async () => {
  const { store, edits } = panel()
  const live = await startPanelPages(store, edits)
  live.open("a")
  await soon()
  host.keep.mockRejectedValueOnce("too_large")
  store.dispatch(setDraft({ draft: textContent("a very long paste") }))
  await soon()
  expect(live.standing("a").kind).toBe("full")
  host.draw.mockRejectedValueOnce("too_large")
  live.open("b")
  live.left(1)
  await soon()
  expect(live.standing("b").kind).toBe("full")
})

it("does not keep the panel waiting for a host that never answers", async () => {
  vi.useFakeTimers()
  host.begin = () => new Promise(() => {})
  const { store, edits } = panel()
  const started = expect(startPanelPages(store, edits)).rejects.toThrow("in time")
  await vi.advanceTimersByTimeAsync(2_000)
  await started
})

it("still gives the words back when the host answers late, beside those typed since (PANELWATCH-002)", async () => {
  const old = panel()
  const live = await startPanelPages(old.store, old.edits)
  live.open("a")
  await soon()
  old.edits.type(view, "Ten minutes late.")
  old.store.dispatch(setDraft({ draft: textContent("half a thought") }))
  await soon()
  const copy = kept.at(-1)?.copy
  let answer: (given: unknown) => void = () => {}
  host.begin = () => new Promise((resolve) => (answer = resolve))
  vi.useFakeTimers()
  const next = panel()
  const started = expect(startPanelPages(next.store, next.edits)).rejects.toThrow()
  await vi.advanceTimersByTimeAsync(2_000)
  await started
  next.store.dispatch(setDraft({ draft: textContent("typed since") }))
  next.edits.type(view, "Never mind.")
  next.edits.putBack(view)
  expect(host.isBack).not.toHaveBeenCalled()
  answer({ window: 2, copy, stopped: [] })
  await vi.advanceTimersByTimeAsync(10)
  const drafts = next.store
    .getState()
    .conversation.conversations.map(({ draft }) => draft)
  expect(drafts).toEqual([textContent("half a thought"), textContent("typed since")])
  expect(next.edits.of(view.viewId)).toBeUndefined()
  expect(host.isBack).toHaveBeenCalledWith(2)
})

it("a late answer leaves a message sent and stopped since as it is (PANELWATCH-002)", async () => {
  const old = panel()
  const live = await startPanelPages(old.store, old.edits)
  live.open("a")
  await soon()
  const copy = host.draw.mock.calls[0]?.[0].copy
  let answer: (given: unknown) => void = () => {}
  host.begin = () => new Promise((resolve) => (answer = resolve))
  const next = panel()
  next.submit.mockRejectedValueOnce(new Error("the line dropped"))
  vi.useFakeTimers()
  const started = expect(startPanelPages(next.store, next.edits)).rejects.toThrow()
  await vi.advanceTimersByTimeAsync(2_000)
  await started
  vi.useRealTimers()
  next.store.dispatch(bindConversation({ id: "c0", serverId: chat }))
  await next.store.dispatch(
    sendDraft({ id: "c0", content: textContent("sent since"), connected: true }),
  )
  const waiting = () => {
    const [turn] = next.store
      .getState()
      .conversation.conversations.flatMap(({ id, turns }) =>
        turns.flatMap((each) => (each.from === "user" ? [{ ...each, chat: id }] : [])),
      )
    if (!turn?.turnId) throw new Error("nothing is waiting")
    return turn
  }
  expect(waiting().receipt).toBe("unknown")
  const [target] = executionTargets({
    sessionId: chat,
    messages: [{ turnId: waiting().turnId ?? "" }],
    pending: [],
  })
  if (!target) throw new Error("no target")
  await next.store.dispatch(
    controlConversation({ id: "c0", control: { kind: "stop", target } }),
  )
  answer({ window: 2, copy, stopped: [] })
  await soon()
  expect(host.isBack).toHaveBeenCalledWith(2)
  next.stop.mockClear()
  await next.store.dispatch(
    controlConversation({ id: waiting().chat, control: { kind: "retry", target } }),
  )
  expect(next.submit).toHaveBeenCalledTimes(2)
  expect(next.stop).toHaveBeenCalledTimes(1)
})
