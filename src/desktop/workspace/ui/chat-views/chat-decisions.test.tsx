// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { ClockProvider } from "../../../../clock"
import {
  createWidgetRegistry,
  WidgetRegistryProvider,
  type WidgetPlugin,
} from "../../../widgets"
import { DictationProvider } from "../../../dictation"
import { sampleDictation } from "../../../../dictation/fixture/sample-dictation"
import type { DecisionSource } from "../../application/ports"
import {
  changeModel,
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import { selectOutbox, selectSession } from "../../adapters/store/selectors"
import { workspaceActions } from "../../adapters/store/slice"
import type { Decision, DecisionOutcome } from "../../model/decisions"
import type { OwnerAsk } from "../../model/workspace-index"
import {
  astra,
  opus,
  controlledAnimationFrames,
  fakeSource,
  flushAnimationFrames,
  settle,
  testStore,
  type AnimationFrames,
  type FakeSource,
} from "../../testing"
import { ThreeColumns } from "../layouts/three-columns"
import { emptyTranscript } from "../../model/transcript"
import { DecisionAnswersProvider } from "../decisions/decision-answers"
import { DecisionPortsProvider } from "../decisions/decision-ports"
import { DecisionsProvider } from "../chrome/decisions-source"
import { sampleDecisionInsights } from "../../adapters/in-memory/sample-decision-insights"

const minute = 60_000
const now = 100 * minute

let host: HTMLDivElement
let root: Root
let animation: AnimationFrames

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  animation = controlledAnimationFrames()
  class Observer {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  Element.prototype.scrollIntoView ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  animation.restore()
})

function ask(askId: string): OwnerAsk {
  return {
    askId,
    question: `Question ${askId}?`,
    choices: [
      { label: "Ship", consequence: "Goes out today." },
      { label: "Wait", consequence: "Goes out Monday." },
    ],
    recommended: 0,
    reason: "It is ready.",
  }
}

function decision(askId: string, askedAt: number, outcome: DecisionOutcome): Decision {
  return { ask: ask(askId), askedAtMs: askedAt * minute, outcome }
}

const settled: readonly Decision[] = [
  decision("d3", 75, {
    state: "decided",
    settledBy: "session" as const,
    text: "Not yet. Ask me Monday.",
    atMs: 80 * minute,
  }),
  decision("d2", 70, { state: "replaced", atMs: 75 * minute }),
  decision("d1", 60, {
    state: "decided",
    settledBy: "session" as const,
    text: "Ship",
    choice: 0,
    atMs: 61 * minute,
  }),
  decision("d4", 50, {
    state: "decided",
    settledBy: "session" as const,
    text: "Wait",
    choice: 1,
    atMs: 52 * minute,
  }),
]

function decisionsOf(list: () => readonly Decision[] | Error) {
  const reads: string[] = []
  const pauses: [string, string, boolean][] = []
  const source: DecisionSource = {
    decisions: async (sessionId) => {
      reads.push(sessionId)
      const answer = list()
      if (answer instanceof Error) throw answer
      return answer
    },
    pauseAutoPick: async (sessionId, askId, paused) => {
      pauses.push([sessionId, askId, paused])
      return true
    },
  }
  return { source, reads, pauses }
}

async function render(source: DecisionSource, fake: FakeSource = fakeSource()) {
  const store = testStore(fake)
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(followWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <WidgetRegistryProvider registry={createWidgetRegistry<WidgetPlugin>([])}>
          <ClockProvider now={() => now} elapsed={() => now}>
            <DecisionsProvider source={source}>
              <DecisionAnswersProvider>
                <DictationProvider dictation={sampleDictation()}>
                  <ThreeColumns hostKind="browser" browserSurface />
                </DictationProvider>
              </DecisionAnswersProvider>
            </DecisionsProvider>
          </ClockProvider>
        </WidgetRegistryProvider>
      </Provider>,
    ),
  )
  await frames()
  await click(host.querySelector("[data-chat-context-button]"))
  await settle()
  await frames()
  return store
}

const frames = () => flushAnimationFrames(animation, act)
const click = async (element: Element | null | undefined) => {
  if (!element) throw new Error("nothing to click")
  await act(async () => (element as HTMLElement).click())
  await frames()
}
const section = () => host.querySelector('[data-chat-context-section="decisions"]')
const dialog = () => document.querySelector("[data-decisions-dialog]")
const openView = async () => {
  if (!dialog())
    await click(section()?.querySelector('[data-chat-context-open="decisions"]'))
}
const rows = async () => {
  await openView()
  await click(dialog()?.querySelector('[data-filter="all"]'))
  return listed()
}
const openOn = async (askId: string) => {
  await openView()
  if (!dialog()?.querySelector(`li[data-decision="${askId}"]`))
    await click(dialog()?.querySelector('[data-filter="all"]'))
  await click(dialog()?.querySelector(`li[data-decision="${askId}"] > button`))
}
const listed = () =>
  [...(dialog()?.querySelectorAll("li[data-decision]") ?? [])].map((row) =>
    row.getAttribute("data-decision"),
  )
const pressedFilter = () =>
  dialog()
    ?.querySelector(
      '[data-filter][aria-pressed="true"], [data-filter][aria-checked="true"], [data-filter][data-state="on"]',
    )
    ?.getAttribute("data-filter")

describe("Decisions in the focus view", () => {
  it("is one row in the card that counts the chat's decisions and opens them all", async () => {
    const { source } = decisionsOf(() => settled)
    await render(source)
    expect(section()?.textContent).toBe("Decisions4")
    expect(await rows()).toEqual(["d3", "d2", "d1", "d4"])
    expect(dialog()?.textContent).toContain("Your own words")
  })

  it("puts what waits on the person first, and opens the dialog on it under To decide", async () => {
    const fake = fakeSource()
    const { source } = decisionsOf(() => [
      ...settled,
      decision("w", 40, { state: "waiting" }),
    ])
    const store = await render(source, fake)
    expect(section()?.textContent).toBe("Decisions1 to decide")
    await openView()
    expect(dialog()?.querySelector('[data-decision-detail="w"]')).not.toBeNull()
    expect(pressedFilter()).toBe("waiting")
    expect(listed()).toEqual(["w"])
    expect(dialog()?.querySelector("[data-owner-ask]")).toBeNull()
    expect(selectSession(store.getState(), "a")?.ask).toBeUndefined()
  })

  it("opens on All when nothing waits; Decided keeps the replaced ones too", async () => {
    const { source } = decisionsOf(() => settled)
    await render(source)
    await openView()
    expect(pressedFilter()).toBe("all")
    expect(listed()).toEqual(["d3", "d2", "d1", "d4"])
    await click(dialog()?.querySelector('[data-filter="waiting"]'))
    expect(listed()).toEqual([])
    expect(dialog()?.textContent).toContain("Nothing waits on you")
    await click(dialog()?.querySelector('[data-filter="decided"]'))
    expect(listed()).toEqual(["d3", "d2", "d1", "d4"])
  })

  it("shows a settled decision's choices, the one picked, and what was said", async () => {
    const { source } = decisionsOf(() => settled)
    await render(source)
    await openOn("d3")
    const detail = dialog()?.querySelector('[data-decision-detail="d3"]')
    expect(detail?.textContent).toContain("You answered in your own words")
    expect(detail?.querySelector("blockquote")?.textContent).toBe(
      "Not yet. Ask me Monday.",
    )
    await click(dialog()?.querySelector('li[data-decision="d1"] > button'))
    const picked = dialog()?.querySelector('[data-decision-detail="d1"] [data-chosen]')
    expect(picked?.textContent).toContain("Ship")
  })

  it("answers the chat's waiting ask from the expanded card, with a note", async () => {
    const fake = fakeSource()
    const detailed: Decision = {
      ask: {
        ...ask("live"),
        summary: "The fix is reviewed.",
        choices: [
          {
            label: "Ship",
            consequence: "Goes out today.",
            undo: "easy",
            effort: "small",
            pros: ["Fixed today"],
          },
          {
            label: "Wait",
            consequence: "Goes out Monday.",
            undo: "costly",
            cons: ["Users wait"],
          },
        ],
      },
      askedAtMs: 90 * minute,
      outcome: { state: "waiting" },
    }
    const { source } = decisionsOf(() => [detailed])
    const store = await render(source, fake)
    const summary = selectSession(store.getState(), "a")
    if (!summary) throw new Error("no session a")
    await act(async () =>
      fake.emit({
        kind: "session",
        session: { ...summary, ask: detailed.ask, revision: summary.revision + 1 },
      }),
    )
    await settle()
    await frames()
    await openOn("live")
    const detail = dialog()?.querySelector('[data-decision-detail="live"]')
    expect(detail?.querySelector("h3")?.textContent).toBe("Question live?")
    expect(detail?.textContent).toContain("The fix is reviewed.")
    expect(detail?.textContent).toContain("Fixed today")
    expect(detail?.textContent).toContain("Users wait")
    expect(detail?.textContent).toContain("Small effort")
    expect(detail?.textContent).toContain("Costly to undo")
    expect(detail?.querySelector("[data-decisions-reason]")?.textContent).toBe(
      "It is ready.",
    )
    const send = () => document.querySelector<HTMLButtonElement>("[data-decisions-send]")
    expect(send()?.textContent).toBe("Go with Ship")
    expect(send()?.disabled).toBe(false)
    await click(detail?.querySelector('[data-decisions-choice="Wait"]'))
    expect(send()?.getAttribute("aria-label")).toBe("Send Wait")
    const note = document.querySelector<HTMLInputElement>("[data-decisions-own]")
    if (!note) throw new Error("no note")
    await act(async () => {
      const set = Object.getOwnPropertyDescriptor(
        HTMLInputElement.prototype,
        "value",
      )?.set
      set?.call(note, "Monday is fine")
      note.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await click(send())
    await settle()
    const sent = fake.calls.filter(([method]) => method === "send")
    expect(sent).toHaveLength(1)
    expect(sent[0]?.[1]).toMatchObject({ sessionId: "a", text: "Wait. Monday is fine" })
  })

  it("[DICTATE-005|unit|closing-cancels] takes no more words into an answer that is on its way", async () => {
    const fake = fakeSource()
    const live = decision("live", 90, { state: "waiting" })
    const store = await render(decisionsOf(() => [live]).source, fake)
    const summary = selectSession(store.getState(), "a")
    if (!summary) throw new Error("no session a")
    await act(async () => {
      fake.emit({
        kind: "session",
        session: { ...summary, ask: live.ask, revision: summary.revision + 1 },
      })
      fake.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: 2,
          agent: "claude",
          model: opus,
          activity: { label: "Working", since: 1 },
        },
      })
      store.dispatch(changeModel({ sessionId: "a", model: astra }))
    })
    await openOn("live")
    await click(dialog()?.querySelector("[data-decisions-choice-own]"))
    const microphone = () =>
      dialog()?.querySelector<HTMLButtonElement>("[data-speak]") ?? undefined
    const speak = async () => {
      await click(microphone())
      await act(async () => settle(5))
    }
    await act(async () => settle(5))
    await speak()
    await speak()
    expect(dialog()?.querySelector("input")?.value).toBe("It is Monday, not Friday.")
    expect(microphone()?.disabled).toBe(false)
    await click(dialog()?.querySelector("[data-decisions-send]"))
    expect(dialog()?.querySelector("[data-decisions-waiting]")).not.toBeNull()
    expect(microphone()?.disabled).toBe(true)
  })

  it("[MODEL-080|test|chat-answer-flight] holds the dialog answer across a queued send and an uncertain outcome", async () => {
    const fake = fakeSource()
    const live = decision("live", 90, { state: "waiting" })
    const { source } = decisionsOf(() => [live])
    const store = await render(source, fake)
    const summary = selectSession(store.getState(), "a")
    if (!summary) throw new Error("no session a")
    await act(async () => {
      fake.emit({
        kind: "session",
        session: { ...summary, ask: live.ask, revision: summary.revision + 1 },
      })
      fake.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: 2,
          agent: "claude",
          model: opus,
          activity: { label: "Working", since: 1 },
        },
      })
      store.dispatch(changeModel({ sessionId: "a", model: astra }))
    })
    await openOn("live")
    const send = () => dialog()?.querySelector<HTMLButtonElement>("[data-decisions-send]")
    await click(dialog()?.querySelector('[data-decisions-choice="Wait"]'))
    await click(send())
    expect(dialog()?.textContent).not.toContain("Not sent")
    expect(dialog()?.querySelector("[data-decisions-waiting]")?.textContent).toBe(
      "Waiting for this turn to finish",
    )
    expect(send()?.disabled).toBe(true)
    await click(send())
    expect(store.getState().workspace.outbox.a).toHaveLength(1)
    fake.refuse("send", "unavailable")
    await act(async () => {
      fake.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: 3,
          agent: "claude",
          model: opus,
        },
      })
      await settle(20)
    })
    expect(dialog()?.textContent).toContain("Not known if it was sent")
    expect(send()?.disabled).toBe(true)
    expect(fake.calls.filter(([method]) => method === "send")).toHaveLength(1)
  })

  it("shows an access request without answering it, since its red card raises the access", async () => {
    const fake = fakeSource()
    const access: Decision = {
      ask: {
        ...ask("live"),
        choices: [
          { label: "Approve", consequence: "Raises this chat to Full access." },
          { label: "Not now", consequence: "Keeps this chat's access as it is." },
        ],
        recommended: 1,
        access: { mode: "full", grants: ["a", "b", "c"] },
      },
      askedAtMs: 90 * minute,
      outcome: { state: "waiting" },
    }
    const { source } = decisionsOf(() => [access])
    const store = await render(source, fake)
    const summary = selectSession(store.getState(), "a")
    if (!summary) throw new Error("no session a")
    await act(async () =>
      fake.emit({
        kind: "session",
        session: { ...summary, ask: access.ask, revision: summary.revision + 1 },
      }),
    )
    await settle()
    await frames()
    await openOn("live")
    const detail = dialog()?.querySelector('[data-decision-detail="live"]')
    expect(detail?.textContent).toContain("Answer it in the chat.")
    expect(document.querySelector("[data-decisions-answer]")).toBeNull()
    expect(detail?.querySelector("[data-decisions-choice]")).toBeNull()
  })

  it("reads again when the chat's ask changes, and says so when a read fails", async () => {
    const fake = fakeSource()
    let answer: readonly Decision[] | Error = settled
    const { source, reads } = decisionsOf(() => answer)
    const store = await render(source, fake)
    expect(reads).toEqual(["a"])
    answer = new Error("offline")
    const summary = selectSession(store.getState(), "a")
    if (!summary) throw new Error("no session a")
    await act(async () =>
      fake.emit({
        kind: "session",
        session: { ...summary, ask: ask("next"), revision: summary.revision + 1 },
      }),
    )
    await settle()
    await frames()
    expect(reads).toEqual(["a", "a"])
    expect(await rows()).toEqual(["d3", "d2", "d1", "d4"])
    expect(dialog()?.textContent).toContain("Could not refresh")
    answer = settled.slice(1, 3)
    await click(dialog()?.querySelector("[data-decisions-failed] button"))
    await settle()
    await frames()
    expect(reads).toEqual(["a", "a", "a"])
    expect(await rows()).toEqual(["d2", "d1"])
    expect(dialog()?.querySelector("[data-decisions-failed]")).toBeNull()
  })

  it("says when the first read fails, and reads again on Try again", async () => {
    let answer: readonly Decision[] | Error = new Error("offline")
    const { source, reads } = decisionsOf(() => answer)
    await render(source)
    expect(section()?.textContent).toContain("Decisions could not be read")
    answer = settled
    await click(section()?.querySelector("[data-decisions-failed] button"))
    await settle()
    await frames()
    expect(reads).toEqual(["a", "a"])
    expect(await rows()).toEqual(["d3", "d2", "d1", "d4"])
  })

  it("counts down to auto-pick on the chat's ask, and pauses it in one tap", async () => {
    const fake = fakeSource()
    let held = false
    const waiting = (): Decision => ({
      ...decision("live", 99, { state: "waiting" }),
      autoPick: held
        ? { state: "paused" }
        : { state: "due", atMs: now + 4 * minute + 5_000 },
    })
    const { source, pauses } = decisionsOf(() => [waiting()])
    const store = await render(source, fake)
    expect(section()?.textContent).toBe("Decisions1 to decide")
    const summary = selectSession(store.getState(), "a")
    if (!summary) throw new Error("no session a")
    await act(async () =>
      fake.emit({
        kind: "session",
        session: { ...summary, ask: ask("live"), revision: summary.revision + 1 },
      }),
    )
    await settle()
    await frames()
    const line = () => host.querySelector('[data-owner-ask="live"] [data-auto-pick-line]')
    expect(line()?.textContent).toContain("Picks Ship in 4:05")
    held = true
    await click(line()?.querySelector('[data-auto-pick-hold="pause"]'))
    await settle()
    await frames()
    expect(pauses).toEqual([["a", "live", true]])
    expect(line()?.getAttribute("data-auto-pick-line")).toBe("paused")
    expect(line()?.textContent).toContain("Auto-pick paused")
    held = false
    await click(line()?.querySelector('[data-auto-pick-hold="resume"]'))
    await settle()
    await frames()
    expect(pauses).toEqual([
      ["a", "live", true],
      ["a", "live", false],
    ])
    expect(line()?.getAttribute("data-auto-pick-line")).toBe("due")
  })

  it("[DHLP-002|test|surfaced-ask-reads-again] reads again when the helper lets the same question through, with the card and the chat both watching", async () => {
    const fake = fakeSource()
    let through = false
    const live = () => ({
      ...ask("live"),
      screeningDeadlineMs: now + minute,
      ...(through ? { shownAtMs: now } : {}),
    })
    const { source, reads } = decisionsOf(() => [
      {
        ...decision("live", 99, { state: "waiting" }),
        ask: live(),
        ...(through ? { autoPick: { state: "due", atMs: now + 4 * minute } } : {}),
      },
    ])
    const store = await render(source, fake)
    const say = async () => {
      const row = selectSession(store.getState(), "a")
      if (!row) throw new Error("no session a")
      await act(async () =>
        fake.emit({
          kind: "session",
          session: { ...row, ask: live(), revision: row.revision + 1 },
        }),
      )
      await settle()
      await frames()
    }
    await say()
    expect(section()?.textContent).toBe("Decisions1")
    await openOn("live")
    const detail = () => dialog()?.querySelector('[data-decision-detail="live"]')
    expect(detail()?.querySelector(".decisions-detail-meta")?.textContent).toContain(
      "Screening…",
    )
    expect(detail()?.textContent).not.toContain("Answer it in the chat")
    expect(document.querySelector("[data-decisions-answer]")).toBeNull()
    const before = reads.length
    through = true
    await say()
    expect(reads).toHaveLength(before + 1)
    const line = document.querySelector("[data-decisions-answer] [data-auto-pick-line]")
    expect(line?.textContent).toContain("Picks Ship in 4:00")
    expect(line?.querySelector('[aria-label="Wait for me"]')).not.toBeNull()
  })

  it("says a decision was auto-picked, and Change my answer sends another choice", async () => {
    const fake = fakeSource()
    const { source } = decisionsOf(() => [
      decision("auto", 90, {
        state: "decided",
        text: "Ship. Picked for you on “Question auto?”: no answer in 5 minutes.",
        choice: 0,
        settledBy: "auto_pick" as const,
        atMs: 95 * minute,
      }),
    ])
    await render(source, fake)
    expect(section()?.textContent).toBe("Decisions1")
    await openOn("auto")
    const detail = () => dialog()?.querySelector('[data-decision-detail="auto"]')
    expect(detail()?.textContent).toContain("Auto-picked Ship")
    expect(detail()?.textContent).toContain("No answer in time")
    expect(detail()?.querySelector("blockquote")).toBeNull()
    await click(detail()?.querySelector("[data-change-answer]"))
    const offered = [
      ...(detail()?.querySelectorAll("[data-change-answer-choice]") ?? []),
    ].map((choice) => choice.getAttribute("data-change-answer-choice"))
    expect(offered).toEqual(["Wait"])
    await click(detail()?.querySelector('[data-change-answer-choice="Wait"]'))
    await settle()
    await frames()
    const sent = fake.calls.filter(([method]) => method === "send")
    expect(sent).toHaveLength(1)
    expect(sent[0]?.[1]).toMatchObject({
      sessionId: "a",
      text: "Wait. Changed from the auto-pick on “Question auto?”",
      followUpOf: "auto",
    })
    expect(detail()?.querySelector("[data-change-answer-sent]")?.textContent).toBe(
      "Sent: Wait",
    )
  })

  it("[DHLP-012|test|change-says-why-not] a changed answer waits for the turn, and is not called sent once it is discarded", async () => {
    const { source } = decisionsOf(() => [
      decision("auto", 90, {
        state: "decided",
        text: "Ship",
        choice: 0,
        settledBy: "auto_pick" as const,
        atMs: 95 * minute,
      }),
    ])
    const fake = fakeSource()
    const store = await render(source, fake)
    fake.hold("send")
    const queueModel = selectSession(store.getState(), "a")?.model
    if (!queueModel) throw new Error("the chat has no model")
    act(() => {
      store.dispatch(
        workspaceActions.messageSent({
          sessionId: "a",
          initiator: "person",
          message: {
            id: "ahead",
            role: "user",
            at: now,
            parts: [{ kind: "text", text: "First" }],
            delivery: { state: "sending" },
          },
        }),
      )
      store.dispatch(
        workspaceActions.messageWaiting({
          sessionId: "a",
          messageId: "ahead",
          delivery: {
            state: "waiting",
            model: queueModel,
            initiator: "person",
          },
        }),
      )
    })
    await openOn("auto")
    const detail = () => dialog()?.querySelector('[data-decision-detail="auto"]')
    await click(detail()?.querySelector("[data-change-answer]"))
    await click(detail()?.querySelector('[data-change-answer-choice="Wait"]'))
    await settle()
    const line = () => detail()?.querySelector("[data-change-answer-sent]")?.textContent
    expect(line()).toBe("Sends after this turn: Wait")
    const queued = selectOutbox(store.getState(), "a").find((row) => row.followUpOf)
    act(() => {
      store.dispatch(
        workspaceActions.unsentDiscarded({ sessionId: "a", messageId: queued?.id ?? "" }),
      )
    })
    expect(line()).toBeUndefined()
    expect(detail()?.querySelector('[data-change-answer-choice="Wait"]')).not.toBeNull()
  })

  it("offers Change my answer while a newer ask waits, since a follow-up never answers it", async () => {
    const { source } = decisionsOf(() => [
      decision("next", 97, { state: "waiting" }),
      decision("auto", 90, {
        state: "decided",
        text: "Ship. Picked for you on “Question auto?”: no answer in 5 minutes.",
        choice: 0,
        settledBy: "auto_pick" as const,
        atMs: 95 * minute,
      }),
    ])
    await render(source)
    await openOn("auto")
    const detail = dialog()?.querySelector('[data-decision-detail="auto"]')
    expect(detail?.textContent).toContain("Auto-picked Ship")
    expect(detail?.querySelector("[data-change-answer]")).not.toBeNull()
  })

  it("reads again when a due pick has not landed a few seconds past its time", async () => {
    const fake = fakeSource()
    const { source, reads } = decisionsOf(() => [
      {
        ...decision("live", 90, { state: "waiting" }),
        autoPick: { state: "due", atMs: now - 10_000 },
      },
    ])
    const store = await render(source, fake)
    const summary = selectSession(store.getState(), "a")
    if (!summary) throw new Error("no session a")
    const before = reads.length
    await act(async () =>
      fake.emit({
        kind: "session",
        session: { ...summary, ask: ask("live"), revision: summary.revision + 1 },
      }),
    )
    await settle()
    await frames()
    const line = host.querySelector('[data-owner-ask="live"] [data-auto-pick-line]')
    expect(line?.textContent).toContain("Picking Ship…")
    expect(reads.length).toBeGreaterThanOrEqual(before + 2)
  })

  it("is not there beside no source of decisions", async () => {
    const store = testStore(fakeSource())
    await store.dispatch(loadWorkspace())
    await settle()
    store.dispatch(openSession({ sessionId: "a" }))
    await settle()
    await act(async () =>
      root.render(
        <Provider store={store}>
          <WidgetRegistryProvider registry={createWidgetRegistry<WidgetPlugin>([])}>
            <ClockProvider now={() => now} elapsed={() => now}>
              <DecisionAnswersProvider>
                <ThreeColumns hostKind="browser" browserSurface />
              </DecisionAnswersProvider>
            </ClockProvider>
          </WidgetRegistryProvider>
        </Provider>,
      ),
    )
    await frames()
    await click(host.querySelector("[data-chat-context-button]"))
    expect(host.querySelector("[data-chat-context]")).not.toBeNull()
    expect(section()).toBeNull()
  })

  it("[DHLP-002|test|chat-decisions-returned-by-helper] distinguishes helper-returned asks with Show me anyway from person-returned asks", async () => {
    const fake = fakeSource()
    const insights = sampleDecisionInsights({ now: () => now })
    const shownCalls: [string, string][] = []
    const wrappedInsights = {
      ...insights,
      showAnyway: async (sessionId: string, askId: string) => {
        shownCalls.push([sessionId, askId])
        return { answer: "shown", askId: "again" } as const
      },
    }
    const helperReturned = (askId: string) =>
      decision(askId, 85, {
        state: "returned",
        settledBy: "helper",
        reason: "Already answered in project instructions.",
        atMs: 86 * minute,
      })
    let shownAgain = false
    const { source } = decisionsOf(() => [
      {
        ...helperReturned("helperRet"),
        ...(shownAgain ? {} : { canShowAnyway: true as const }),
      },
      helperReturned("shownBefore"),
      decision("pillRet", 80, {
        state: "returned",
        settledBy: "pill",
        reason: "Please pick the simpler option yourself.",
        atMs: 81 * minute,
      }),
    ])
    const store = testStore(fake)
    await store.dispatch(loadWorkspace())
    await settle()
    store.dispatch(followWorkspace())
    store.dispatch(openSession({ sessionId: "a" }))
    await settle()
    await act(async () =>
      root.render(
        <Provider store={store}>
          <WidgetRegistryProvider registry={createWidgetRegistry<WidgetPlugin>([])}>
            <ClockProvider now={() => now} elapsed={() => now}>
              <DecisionsProvider source={source}>
                <DecisionPortsProvider insights={wrappedInsights} call={undefined}>
                  <DecisionAnswersProvider>
                    <ThreeColumns hostKind="browser" browserSurface />
                  </DecisionAnswersProvider>
                </DecisionPortsProvider>
              </DecisionsProvider>
            </ClockProvider>
          </WidgetRegistryProvider>
        </Provider>,
      ),
    )
    await frames()
    await click(host.querySelector("[data-chat-context-button]"))
    await settle()
    await frames()

    await openOn("helperRet")
    const helperBanner = dialog()?.querySelector('[data-returned-by="helper"]')
    expect(helperBanner?.textContent).toContain("Sent back by the helper")
    const showBtn = helperBanner?.querySelector('[data-decision-show-anyway="helperRet"]')
    expect(showBtn?.textContent).toBe("Show me anyway")
    expect(showBtn?.getAttribute("aria-label")).toBe(
      "Show me anyway: Question helperRet?",
    )
    await click(showBtn)
    await settle()
    expect(shownCalls).toEqual([["a", "helperRet"]])
    expect(helperBanner?.querySelector('[role="status"]')?.textContent).toBe(
      "It is back in Decisions.",
    )
    await click(showBtn)
    expect(shownCalls).toHaveLength(1)

    shownAgain = true
    const row = selectSession(store.getState(), "a")
    if (!row) throw new Error("no session a")
    await act(async () =>
      fake.emit({
        kind: "session",
        session: { ...row, ask: ask("again"), revision: row.revision + 1 },
      }),
    )
    await settle()
    await frames()
    const after = dialog()?.querySelector('[data-returned-by="helper"]')
    expect(after?.querySelector("[data-decision-show-anyway]")).toBeNull()
    expect(after?.querySelector('[role="status"]')?.textContent).toBe(
      "It is back in Decisions.",
    )

    await openOn("shownBefore")
    const before = dialog()?.querySelector('[data-returned-by="helper"]')
    expect(before?.textContent).toContain("Sent back by the helper")
    expect(before?.querySelector("[data-decision-show-anyway]")).toBeNull()
    expect(before?.querySelector('[role="status"]')).toBeNull()

    await openOn("pillRet")
    const pillBanner = dialog()?.querySelector('[data-returned-by="pill"]')
    expect(pillBanner?.textContent).toContain("You sent it back")
    expect(pillBanner?.querySelector("[data-decision-show-anyway]")).toBeNull()
  })
})
