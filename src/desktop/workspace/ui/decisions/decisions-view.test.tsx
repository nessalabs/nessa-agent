// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import {
  changeModel,
  discardUnsent,
  followWorkspace,
  loadWorkspace,
  resendMessage,
} from "../../adapters/store/commands"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectComposerDraft,
  selectWaitingDecisions,
} from "../../adapters/store/selectors"
import { paneIds } from "../../application/workspace-state"
import { OpeningRefused } from "../transcript/opening-refused"
import { UnsentRow } from "../transcript/unsent-row"
import type { OwnerAsk, SessionSummary } from "../../model/workspace-index"
import { emptyTranscript, refusedOpening } from "../../model/transcript"
import {
  astra,
  fakeSource,
  opus,
  settle,
  summary,
  testIndex,
  testStore,
} from "../../testing"
import { WorkspaceSourceError, type DecisionSource } from "../../application/ports"
import { retention } from "../../model/retention"
import { DecisionsProvider, useDecisions } from "../chrome/decisions-source"
import { DecisionAnswersProvider } from "./decision-answers"
import { DecisionsHost, type DecisionTarget, type IssueLink } from "./decisions-opening"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Element.prototype.scrollIntoView = () => {}
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const ask = (askId: string, undo: "easy" | "no"): OwnerAsk => ({
  askId,
  question: `Question ${askId}?`,
  summary: `What ${askId} is about.`,
  choices: [
    { label: `Yes ${askId}`, consequence: "It goes ahead.", undo },
    { label: `No ${askId}`, consequence: "It stops.", undo: "easy" },
  ],
  recommended: 0,
  reason: `Why yes on ${askId}.`,
})

function TranscriptFailures() {
  const rows = useWorkspaceSelector((state) => state.workspace.outbox.a)
  if (rows?.some((row) => refusedOpening(row.delivery)))
    return <OpeningRefused sessionId="a" agent="claude" />
  return rows?.map((message) => (
    <UnsentRow key={message.id} sessionId="a" message={message} />
  ))
}

function DialogRead() {
  const read = useDecisions("a")
  return read.state === "none" ? null : (
    <button
      data-dialog-read={read.state}
      data-dialog-decided={
        read.decisions?.filter((one) => one.outcome.state === "decided").length ?? 0
      }
      onClick={read.retry}
    >
      Refresh
    </button>
  )
}

async function open(
  on?: DecisionTarget,
  decisions?: DecisionSource,
  extra: {
    watchDialog?: boolean
    title?: string
    issueLink?: IssueLink
    onClose?: () => void
    holdMs?: number
    beside?: SessionSummary
  } = {},
) {
  const index = testIndex()
  const sessions = index.sessions.map((session) =>
    session.id === "a"
      ? summary("a", "desktop", 100, "needs-you", { ask: ask("one", "easy") })
      : session.id === "b"
        ? summary("b", "desktop", 200, "needs-you", {
            running: true,
            ask: ask("two", "no"),
          })
        : session,
  )
  const source = fakeSource({ ...index, sessions })
  const records: DecisionSource = {
    decisions: async (sessionId) => {
      const item = sessions.find((row) => row.id === sessionId)?.ask
      const sent = sends(source)
        .map(
          ([, message]) =>
            message as { sessionId: string; text: string; returnsAsk?: true },
        )
        .filter((message) => message.sessionId === sessionId)
        .at(-1)
      if (!item || !sent) return []
      return [
        {
          ask: item,
          askedAtMs: 1,
          outcome: sent.returnsAsk
            ? {
                state: "returned" as const,
                settledBy: "pill" as const,
                atMs: 2,
                reason: sent.text.trim().slice(0, 1024),
              }
            : {
                state: "decided" as const,
                settledBy: "session" as const,
                atMs: 2,
                text: sent.text.trim().slice(0, 1024),
              },
        },
      ]
    },
    pauseAutoPick: async () => true,
  }
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  if (extra.beside) source.emit({ kind: "session", session: extra.beside })
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
          <DecisionsProvider source={decisions ?? records}>
            <DecisionAnswersProvider holdMs={extra.holdMs ?? 0}>
              <TranscriptFailures />
              {extra.watchDialog && <DialogRead />}
              <DecisionsHost
                host="browser"
                surface="browser"
                open
                on={on}
                onClose={extra.onClose ?? (() => {})}
                title={extra.title}
                issueLink={extra.issueLink}
              />
            </DecisionAnswersProvider>
          </DecisionsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  return Object.assign(source, { store })
}

function find<T extends Element = HTMLElement>(
  selector: string,
  from: ParentNode = document,
): T {
  const found = from.querySelector<T>(selector)
  if (!found) throw new Error(`nothing matches ${selector}`)
  return found
}

const view = () => find("[data-decisions-view]")
const waitMs = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))
const sends = (source: ReturnType<typeof fakeSource>) =>
  source.calls.filter((call) => call[0] === "send")

it("opens on the named chat's decision, with its brief beside it", async () => {
  await open({ sessionId: "b" })
  expect(
    view()
      .querySelector("[data-decisions-decide]")
      ?.getAttribute("data-decisions-decide"),
  ).toBe("two")
  const brief = find("[data-decisions-brief]", view())
  expect(brief.textContent).toContain("What two is about.")
  expect(brief.textContent).toContain("Why yes on two.")
  expect(brief.querySelector("[data-decisions-facts]")?.textContent).toBeTruthy()
})

const besideA = () =>
  summary("side", "desktop", 300, "needs-you", {
    sideOf: "a",
    ask: ask("aside", "easy"),
  })

it("SIDECHAT-002: a side chat's question is decided on its own and never among those waiting", async () => {
  const source = await open(
    { sessionId: "side", askId: "aside", from: "chat" },
    undefined,
    { beside: besideA() },
  )
  expect(find("[data-decisions-decide]", view()).dataset.decisionsDecide).toBe("aside")
  expect(view().textContent).not.toContain("Question one?")
  expect(
    selectWaitingDecisions(source.store.getState()).map((each) => each.sessionId),
  ).not.toContain("side")
  await act(async () => find("[data-decisions-send]", view()).click())
  await settle()
  expect(sends(source).map(([, message]) => message)).toEqual([
    expect.objectContaining({
      sessionId: "side",
      text: "Yes aside",
      expectedAskId: "aside",
    }),
  ])
})

it("SIDECHAT-002: the queue leaves a side chat's question out", async () => {
  await open(undefined, undefined, { beside: besideA() })
  expect(view().textContent).toContain("Question one?")
  expect(view().textContent).not.toContain("Question aside?")
})

it("opens on a named ask, and goes to the issue it was asked on, closing first", async () => {
  const steps: string[] = []
  await open({ askId: "two" }, undefined, {
    title: "Needs you",
    onClose: () => steps.push("closed"),
    issueLink: (sessionId, askId) =>
      sessionId === "b"
        ? { label: `Open issue #4 (${askId})`, open: () => steps.push("issue") }
        : null,
  })
  expect(
    view()
      .querySelector("[data-decisions-decide]")
      ?.getAttribute("data-decisions-decide"),
  ).toBe("two")
  expect(document.querySelector('[role="dialog"] h2')?.textContent).toBe("Needs you")
  const link = find<HTMLButtonElement>("[data-decisions-issue]", view())
  expect(link.textContent).toBe("Open issue #4 (two)")
  await act(async () => link.click())
  expect(steps).toEqual(["closed", "issue"])
})

it("shows no issue link for a decision that has none", async () => {
  await open({ sessionId: "a" }, undefined, { issueLink: () => null })
  expect(view().querySelector("[data-decisions-issue]")).toBeNull()
})

it("[DPILL-008|test|pick-without-note] a pick opens its note field and sends nothing; Send then sends the label alone and shows the next", async () => {
  const source = await open({ sessionId: "a" })
  expect(
    find(".decision-pill-go-words", find("[data-decisions-send]", view())).textContent,
  ).toBe("Go with Yes one")
  await act(async () =>
    find<HTMLElement>('[data-decisions-choice="No one"]', view()).click(),
  )
  expect(sends(source)).toEqual([])
  expect(find("[data-decisions-noting]", view()).textContent).toBe("BNo one")
  const field = find<HTMLInputElement>('[data-decisions-own="note"]', view())
  expect(field.placeholder).toBe("Add a note to B (optional)")
  expect(document.activeElement).toBe(field)
  const send = find<HTMLButtonElement>("[data-decisions-send]", view())
  expect(send.getAttribute("aria-label")).toBe("Send No one")
  await act(async () => send.click())
  await act(async () => settle(10))
  expect(sends(source)).toHaveLength(1)
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a", text: "No one" })
  expect(
    view()
      .querySelector("[data-decisions-decide]")
      ?.getAttribute("data-decisions-decide"),
  ).toBe("two")
  expect(view().querySelector("[data-decisions-of]")?.textContent).toContain("1 / 1")
})

async function queueAnswer(decisions?: DecisionSource) {
  const source = await open({ sessionId: "a" }, decisions)
  const { store } = source
  await act(async () => {
    source.emit({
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
  await act(async () => find('[data-decisions-choice="No one"]', view()).click())
  await act(async () => find("[data-decisions-send]", view()).click())
  const [row] = store.getState().workspace.outbox.a
  expect(row.delivery?.state).toBe("waiting")
  expect(sends(source)).toEqual([])
  expect(view().querySelector("[data-decisions-failure]")).toBeNull()
  expect(find("[data-decisions-waiting]", view()).textContent).toBe(
    "Waiting for this turn to finish",
  )
  const button = find<HTMLButtonElement>("[data-decisions-send]", view())
  expect(button.disabled).toBe(true)
  expect(find(".decision-pill-go-words", button).textContent).toBe("Queued")
  return { source, row }
}

async function finishTurn(source: ReturnType<typeof fakeSource>) {
  await act(async () => {
    source.emit({
      kind: "transcript",
      transcript: { ...emptyTranscript("a"), revision: 3, agent: "claude", model: opus },
    })
    await settle(20)
  })
}

it("[MODEL-080|test|queued-ask-replaced] refuses the original answer before changing model or submitting on a replacement ask", async () => {
  const { source, row } = await queueAnswer()
  await act(async () => {
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 300, "needs-you", {
        ask: ask("three", "no"),
        revision: 2,
      }),
    })
  })
  await finishTurn(source)
  expect(sends(source)).toEqual([])
  expect(source.calls.filter(([method]) => method === "setModel")).toEqual([])
  expect(source.store.getState().workspace.outbox.a[0]).toMatchObject({
    id: row.id,
    expectedAskId: "one",
    delivery: { state: "failed", reason: "not-waiting" },
  })
  expect(view().querySelector("[data-decisions-answered]")).toBeNull()
  await act(async () => find('[data-decisions-row="three"]', view()).click())
  await act(async () => find('[data-decisions-choice="No three"]', view()).click())
  expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(false)
})

it.each(["waiting", "replaced", "missing", "auto", "different", "withdrawn"] as const)(
  "[MODEL-080|test|queued-ask-confirmation] does not count a delivered message as an answer when its decision is %s",
  async (state) => {
    const { source } = await queueAnswer({
      decisions: async () => [
        {
          ask: ask("three", "no"),
          askedAtMs: 2,
          outcome: {
            state: "decided",
            settledBy: "session" as const,
            atMs: 3,
            text: "No one",
          },
        },
        ...(state === "missing"
          ? []
          : [
              {
                ask: ask("one", "easy"),
                askedAtMs: 1,
                outcome:
                  state === "auto" || state === "different"
                    ? {
                        state: "decided" as const,
                        settledBy:
                          state === "auto"
                            ? ("auto_pick" as const)
                            : ("session" as const),
                        atMs: 2,
                        text: state === "auto" ? "No one" : "Yes one",
                      }
                    : { state, atMs: 2 },
              },
            ]),
      ],
      pauseAutoPick: async () => true,
    })
    await finishTurn(source)
    expect(sends(source)).toHaveLength(1)
    expect(inFrontAsk()).toBe("one")
    expect(view().querySelector("[data-decisions-answered]")).toBeNull()
    expect(find("[data-decisions-failure]", view()).textContent).toContain("Message sent")
    expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(true)
  },
)

it("checks the original ask again after the model change", async () => {
  const { source } = await queueAnswer()
  source.hold("setModel")
  await finishTurn(source)
  expect(source.calls.filter(([method]) => method === "setModel")).toHaveLength(1)
  await act(async () => {
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 300, "needs-you", {
        ask: ask("three", "no"),
        revision: 2,
      }),
    })
    await source.release("setModel")
    await settle(20)
  })
  expect(sends(source)).toEqual([])
  expect(source.store.getState().workspace.outbox.a[0].delivery).toMatchObject({
    state: "failed",
    reason: "not-waiting",
  })
})

it("keeps the original ask and message on Retry, then treats a gateway stale question as terminal", async () => {
  const { source, row } = await queueAnswer()
  source.refuse("send", "not-supported")
  await finishTurn(source)
  source.refuse("send", "not-waiting", { code: "stale_permission", message: "stale" })
  await act(async () => find("[data-decisions-send]", view()).click())
  const answer = { messageId: row.id, expectedAskId: "one", text: "No one" }
  expect(sends(source).map(([, message]) => message)).toMatchObject([answer, answer])
  expect(find("[data-decisions-failure]", view()).textContent).toContain("no longer asks")
  expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(true)
  expect(
    await source.store.dispatch(
      resendMessage({ sessionId: "a", messageId: row.id, initiator: "person" }),
    ),
  ).toBe("stale")
  expect(sends(source)).toHaveLength(2)
})

it.each(["unsent", "opening"])(
  "[MODEL-080|test|transcript-answer-flight] keeps the selected answer in flight through %s Retry and decision confirmation",
  async (surface) => {
    const { source, row } = await queueAnswer()
    source.refuse(
      "send",
      "not-supported",
      surface === "opening"
        ? { code: "context_not_restored", message: "Could not restore" }
        : undefined,
    )
    await finishTurn(source)
    source.refuse("send", undefined)
    source.hold("send")
    await act(async () => find(`[data-${surface}-retry]`, host).click())
    const send = find<HTMLButtonElement>("[data-decisions-send]", view())
    await act(async () => send.click())
    const answer = { messageId: row.id, expectedAskId: "one", text: "No one" }
    expect(sends(source).map(([, message]) => message)).toEqual([
      expect.objectContaining(answer),
      expect.objectContaining(answer),
    ])
    expect(source.store.getState().workspace.outbox.a).toHaveLength(1)
    expect(send.disabled).toBe(true)
    expect(find(".decision-pill-go-words", send).textContent).toBe("Sending")
    await act(async () => source.release("send"))
    expect(inFrontAsk()).toBe("two")
  },
)

it("[MODEL-080|test|transcript-answer-flight] retries the original row after a different draft was refused", async () => {
  const { source, row } = await queueAnswer()
  source.refuse("send", "not-supported")
  await finishTurn(source)
  await act(async () => find('[data-decisions-choice="Yes one"]', view()).click())
  await act(async () => find("[data-decisions-send]", view()).click())
  expect(source.store.getState().workspace.outbox.a).toHaveLength(2)
  source.refuse("send", undefined)
  await act(async () => find("[data-unsent-retry]", host).click())
  expect(sends(source)).toHaveLength(3)
  expect(sends(source)[2][1]).toMatchObject({
    messageId: row.id,
    expectedAskId: "one",
    text: "No one",
  })
  expect(inFrontAsk()).toBe("two")
})

it.each(["confirmation first", "refresh first"])(
  "[MODEL-080|test|answer-delivery] keeps late confirmation when a dialog refresh fails (%s)",
  async (order) => {
    const records = manualDecision()
    const answer = await records.decisions("a")
    records.decisions.mockResolvedValue([])
    const source = await open({ sessionId: "a" }, records, { watchDialog: true })
    source.refuse("send", "unavailable")
    const row = await directAnswer(source)
    let confirm!: () => void
    let fail!: () => void
    records.decisions
      .mockClear()
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            confirm = () => resolve(answer)
          }),
      )
      .mockImplementationOnce(
        () =>
          new Promise((_, reject) => {
            fail = () => reject(new Error("refresh failed"))
          }),
      )
    await act(async () =>
      source.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: 9,
          messages: [{ id: row.id, at: row.at, role: "user", parts: row.parts }],
        },
      }),
    )
    await act(async () => find("[data-dialog-read]", host).click())
    expect(records.decisions.mock.calls).toEqual([["a"], ["a"]])
    const steps = order === "confirmation first" ? [confirm, fail] : [fail, confirm]
    for (const finish of steps) await act(async () => finish())
    expect(inFrontAsk()).toBe("two")
    const dialog = find("[data-dialog-read]", host)
    expect(dialog.getAttribute("data-dialog-read")).toBe("failed")
    expect(dialog.getAttribute("data-dialog-decided")).toBe("1")
    expect(sends(source)).toHaveLength(1)
  },
)

it("[MODEL-080|test|answer-admission-unknown] allows Retry after an uncertain model change before submission", async () => {
  const { source, row } = await queueAnswer()
  source.refuse("setModel", "unavailable")
  await finishTurn(source)
  expect(sends(source)).toHaveLength(0)
  expect(find("[data-decisions-failure]", view()).textContent).toContain("Not sent.")
  source.refuse("setModel", undefined)
  await act(async () => find("[data-unsent-retry]", host).click())
  expect(sends(source)).toHaveLength(1)
  expect(sends(source)[0][1]).toMatchObject({
    messageId: row.id,
    expectedAskId: "one",
    text: "No one",
  })
  expect(inFrontAsk()).toBe("two")
})

it.each([
  ["unavailable", "unknown", "unavailable"],
  ["not-supported", "stale", "not-waiting"],
] as const)(
  "[MODEL-080|test|answer-admission-unknown] keeps %s distinct from a stale refusal when the ask disappears",
  async (reason, result, after) => {
    const { source, row } = await queueAnswer()
    source.refuse("send", reason)
    await finishTurn(source)
    await act(async () => {
      source.emit({
        kind: "session",
        session: summary("a", "desktop", 300, "idle", { revision: 20 }),
      })
    })
    expect(source.store.getState().workspace.sessions.a.ask).toBeUndefined()
    await act(async () => {
      expect(
        await source.store.dispatch(
          resendMessage({ sessionId: "a", messageId: row.id, initiator: "person" }),
        ),
      ).toBe(result)
    })
    expect(source.store.getState().workspace.outbox.a[0]).toMatchObject({
      id: row.id,
      expectedAskId: "one",
      delivery: { state: "failed", reason: after },
    })
    expect(sends(source)).toHaveLength(1)
    expect(host.querySelector("[data-unsent-retry]")).toBeNull()
    expect(find("[data-unsent]", host).textContent).toContain(
      result === "unknown" ? "Answer unconfirmed" : "This question is no longer waiting",
    )
  },
)

it("shows the same queued status in Accept all without a second submission", async () => {
  const { source } = await queueAnswer()
  await act(async () => find("[data-decisions-accept-all]", view()).click())
  const accept = find("[data-decisions-accept]", view())
  expect(find("[data-decisions-waiting]", accept).textContent).toBe(
    "Waiting for this turn to finish",
  )
  expect(accept.querySelector("[data-decisions-failure]")).toBeNull()
  expect(find<HTMLButtonElement>("[data-decisions-accept-send]", accept).disabled).toBe(
    true,
  )
  expect(sends(source)).toEqual([])
})

it("keeps a queued answer in flight until the original message goes", async () => {
  const { source, row } = await queueAnswer()
  await finishTurn(source)
  expect(sends(source)).toHaveLength(1)
  expect(sends(source)[0][1]).toMatchObject({
    messageId: row.id,
    text: "No one",
    expectedAskId: "one",
  })
  expect(inFrontAsk()).toBe("two")
})

it.each([
  ["not-supported", "Not sent.", false],
  ["unavailable", "Not known if it was sent.", true],
] as const)(
  "shows the actual %s outcome only after the queued answer goes",
  async (reason, words, disabled) => {
    const { source } = await queueAnswer()
    source.refuse("send", reason)
    await finishTurn(source)
    expect(sends(source)).toHaveLength(1)
    expect(view().querySelector("[data-decisions-waiting]")).toBeNull()
    expect(find("[data-decisions-failure]", view()).textContent).toContain(words)
    expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(
      disabled,
    )
  },
)

function manualDecision() {
  return {
    decisions: vi.fn(async (sessionId: string) =>
      sessionId === "a"
        ? [
            {
              ask: ask("one", "easy"),
              askedAtMs: 1,
              outcome: {
                state: "decided" as const,
                settledBy: "session" as const,
                atMs: 2,
                text: "No one",
              },
            },
          ]
        : [],
    ),
    pauseAutoPick: async () => true,
  }
}

async function directAnswer(source: Awaited<ReturnType<typeof open>>) {
  await act(async () => find('[data-decisions-choice="No one"]', view()).click())
  await act(async () => find("[data-decisions-send]", view()).click())
  return source.store.getState().workspace.outbox.a[0]
}

it("[MODEL-080|test|answer-admission-unknown] retries a definite startup refusal under the original message and ask", async () => {
  const source = await open({ sessionId: "a" }, manualDecision())
  const send = vi
    .spyOn(source, "send")
    .mockRejectedValueOnce(
      new WorkspaceSourceError(
        "unavailable",
        undefined,
        { code: "agent_startup_deadline", message: "Starting" },
        false,
      ),
    )
  const row = await directAnswer(source)
  expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(false)
  await act(async () => find("[data-unsent-retry]", host).click())
  const expected = { messageId: row.id, expectedAskId: "one", text: "No one" }
  expect(send.mock.calls.map(([message]) => message)).toMatchObject([expected, expected])
  expect(inFrontAsk()).toBe("two")
})

it.each(["delivered", "failed"] as const)(
  "[MODEL-080|test|answer-delivery] ignores the old refusal until the Retry snapshot is %s",
  async (result) => {
    const records = manualDecision()
    const source = await open({ sessionId: "a" }, records)
    records.decisions.mockClear()
    source.refuse("send", "not-supported", {
      code: "selection_changed",
      message: "Changed",
    })
    const row = await directAnswer(source)
    source.hold("transcript")
    await act(async () => find("[data-unsent-retry]", host).click())
    expect(source.store.getState().workspace.outbox.a[0]).toBe(row)
    expect(
      find(".decision-pill-go-words", find("[data-decisions-send]", view())).textContent,
    ).toBe("Sending")
    expect(records.decisions).not.toHaveBeenCalled()
    if (result === "delivered")
      source.transcripts.set("a", {
        ...emptyTranscript("a"),
        revision: 5,
        messages: [{ id: row.id, at: row.at, role: "user", parts: row.parts }],
      })
    else source.refuse("transcript", "unavailable")
    await act(async () => source.release("transcript"))
    expect(sends(source)).toHaveLength(1)
    if (result === "delivered") {
      expect(inFrontAsk()).toBe("two")
      expect(records.decisions.mock.calls.filter(([id]) => id === "a")).toHaveLength(1)
    } else {
      expect(records.decisions).not.toHaveBeenCalled()
      expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(
        false,
      )
    }
  },
)

it.each(["direct", "retry", "queued", "offscreen"] as const)(
  "[MODEL-080|test|answer-delivery] confirms %s delivery from the transcript before a lost acknowledgement",
  async (path) => {
    const records = manualDecision()
    const queued = path === "queued" ? await queueAnswer(records) : undefined
    const source = queued?.source ?? (await open({ sessionId: "a" }, records))
    records.decisions.mockClear()
    if (path === "retry") {
      source.refuse("send", "not-supported")
      await directAnswer(source)
    }
    source.hold("send")
    source.refuse("send", "unavailable")
    if (queued) await finishTurn(source)
    else if (path === "retry")
      await act(async () => find("[data-unsent-retry]", host).click())
    else await directAnswer(source)
    const [row] = source.store.getState().workspace.outbox.a
    expect(row.delivery?.state).toBe("sending")
    expect(sends(source)).toHaveLength(path === "retry" ? 2 : 1)
    expect(records.decisions).not.toHaveBeenCalled()
    await act(async () => {
      if (path === "offscreen") {
        for (let i = 0; i < retention.unshownConversations; i++) {
          const id = "newer-" + i
          source.emit({ kind: "session", session: summary(id, "desktop", 1000 + i) })
          source.emit({
            kind: "transcript",
            transcript: { ...emptyTranscript(id), revision: 1 },
          })
        }
      }
      source.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: 10,
          messages: [{ id: row.id, at: row.at, role: "user", parts: row.parts }],
        },
      })
    })
    expect(source.store.getState().workspace.outbox.a).toBeUndefined()
    if (path === "offscreen")
      expect(source.store.getState().workspace.transcripts.a).toBeUndefined()
    expect(inFrontAsk()).toBe("two")
    await act(async () => source.release("send"))
    expect(inFrontAsk()).toBe("two")
    expect(records.decisions.mock.calls.filter(([id]) => id === "a")).toHaveLength(1)
    expect(sends(source)).toHaveLength(path === "retry" ? 2 : 1)
  },
)

it.each([
  "direct",
  "queued",
  "retry",
  "dismissed",
  "unmounted",
  "wrong ask",
  "different words",
  "auto",
] as const)(
  "[MODEL-080|test|answer-delivery] checks a late transcript after acknowledgement loss for %s",
  async (path) => {
    const decisions = vi.fn(async (sessionId: string) =>
      sessionId !== "a"
        ? []
        : [
            {
              ask: ask(path === "wrong ask" ? "other" : "one", "easy"),
              askedAtMs: 1,
              outcome: {
                state: "decided" as const,
                settledBy:
                  path === "auto" ? ("auto_pick" as const) : ("session" as const),
                atMs: 2,
                text: path === "different words" ? "Yes one" : "No one",
              },
            },
          ],
    )
    const records = { decisions, pauseAutoPick: async () => true }
    const queued = path === "queued" ? await queueAnswer(records) : undefined
    const source = queued?.source ?? (await open({ sessionId: "a" }, records))
    decisions.mockClear()
    if (path === "retry") {
      source.refuse("send", "not-supported")
      await directAnswer(source)
    }
    source.refuse("send", "unavailable")
    if (queued) await finishTurn(source)
    else if (path === "retry")
      await act(async () => find("[data-unsent-retry]", host).click())
    else await directAnswer(source)
    const [row] = source.store.getState().workspace.outbox.a
    expect(find("[data-decisions-failure]", view()).textContent).toContain("Not known")
    expect(host.querySelector("[data-unsent-retry]")).toBeNull()
    const emit = (sessionId: string, id: string, revision: number) =>
      source.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript(sessionId),
          revision,
          messages: [{ id, at: row.at, role: "user", parts: row.parts }],
        },
      })
    await act(async () => {
      emit("b", row.id, 8)
      emit("a", "other", 8)
      emit("a", row.id, 7)
      if (path === "dismissed")
        source.store.dispatch(discardUnsent({ sessionId: "a", messageId: row.id }))
      if (path === "unmounted") root.render(null)
    })
    expect(decisions).not.toHaveBeenCalled()
    await act(async () => {
      emit("a", row.id, 9)
      emit("a", row.id, 10)
    })
    expect(source.store.getState().workspace.outbox.a).toBeUndefined()
    expect(sends(source)).toHaveLength(path === "retry" ? 2 : 1)
    if (path === "dismissed" || path === "unmounted") {
      expect(decisions).not.toHaveBeenCalled()
      if (path === "dismissed") expect(inFrontAsk()).toBe("one")
      return
    }
    expect(decisions.mock.calls.filter(([id]) => id === "a")).toHaveLength(1)
    if (path === "direct" || path === "queued" || path === "retry") {
      expect(inFrontAsk()).toBe("two")
    } else {
      expect(inFrontAsk()).toBe("one")
      expect(find("[data-decisions-failure]", view()).textContent).toContain(
        "Message sent",
      )
      expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(true)
    }
  },
)

it.each(["receipt", "unrelated", "removal"] as const)(
  "[MODEL-080|test|answer-delivery] uses only accepted evidence for the same message after %s",
  async (path) => {
    const records = manualDecision()
    const source = await open({ sessionId: "a" }, records)
    records.decisions.mockClear()
    if (path !== "receipt") source.hold("send")
    const row = await directAnswer(source)
    const message = { id: row.id, at: row.at, role: "user" as const, parts: row.parts }
    await act(async () => {
      source.emit({
        kind: "transcript",
        transcript: { ...emptyTranscript("b"), revision: 5, messages: [message] },
      })
      source.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: 5,
          messages: [{ ...message, id: "other" }],
        },
      })
      source.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: path === "receipt" ? 6 : 4,
          messages: [message],
        },
      })
      if (path === "removal")
        source.emit({ kind: "session-removed", sessionId: "a", revision: 20 })
      source.refuse("send", "unavailable")
      await source.release("send")
    })
    expect(records.decisions.mock.calls.filter(([id]) => id === "a")).toHaveLength(
      path === "receipt" ? 1 : 0,
    )
    if (path === "unrelated")
      expect(find("[data-decisions-failure]", view()).textContent).toContain("Not known")
    expect(sends(source)).toHaveLength(1)
  },
)

it("[MODEL-080|test|answer-delivery] lets the person answer again after removing the queued message", async () => {
  const records = manualDecision()
  const { source, row } = await queueAnswer(records)
  records.decisions.mockClear()
  await act(async () => {
    source.store.dispatch(discardUnsent({ sessionId: "a", messageId: row.id }))
  })
  expect(records.decisions).not.toHaveBeenCalled()
  expect(view().querySelector("[data-decisions-waiting]")).toBeNull()
  expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(false)
  expect(sends(source)).toEqual([])
})

it("sends the person's own words for Something else", async () => {
  const source = await open({ sessionId: "a" })
  await act(async () => find<HTMLElement>("[data-decisions-choice-own]", view()).click())
  const input = find<HTMLInputElement>("[data-decisions-own]", view())
  expect(document.activeElement).toBe(input)
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      "Ask Dana first",
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a", text: "Ask Dana first" })
})

it("sends the person's own words once on ⌘↵ in the field", async () => {
  const source = await open({ sessionId: "a" })
  await act(async () => find<HTMLElement>("[data-decisions-choice-own]", view()).click())
  const input = find<HTMLInputElement>("[data-decisions-own]", view())
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      "Ask Dana first",
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await press("Enter", { metaKey: true })
  await act(async () => settle(10))
  expect(sends(source)).toHaveLength(1)
})

it("keeps J, K and number keys to themselves while Accept all is open", async () => {
  const source = await open({ sessionId: "a" })
  await act(async () => find<HTMLElement>("[data-decisions-accept-all]", view()).click())
  await press("j")
  await press("1")
  await press("Enter", { metaKey: true })
  await act(async () => settle(10))
  expect(sends(source)).toEqual([])
  await act(async () => find<HTMLElement>("[data-decisions-accept-all]", view()).click())
  expect(inFrontAsk()).toBe("one")
  expect(
    find('[data-decisions-choice="Yes one"]', view()).getAttribute("aria-checked"),
  ).toBe("false")
})

it("ticks only easy-to-undo suggestions in Accept all, and sends each ticked one", async () => {
  const source = await open()
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-accept-all]", view()).click(),
  )
  const boxes = [
    ...view().querySelectorAll<HTMLInputElement>(
      '[data-decisions-accept] input[type="checkbox"]',
    ),
  ]
  expect(boxes.map((box) => box.checked)).toEqual([true, false])
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-accept-send]", view()).click(),
  )
  await act(async () => settle(10))
  expect(sends(source).map((call) => call[1])).toEqual([
    expect.objectContaining({ sessionId: "a", text: "Yes one" }),
  ])
})

it("leaves a replaced ask unticked in Accept all, so nothing unseen is sent", async () => {
  const source = await open()
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-accept-all]", view()).click(),
  )
  act(() =>
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 300, "needs-you", {
        ask: ask("three", "no"),
        revision: 2,
      }),
    }),
  )
  await act(async () => settle(10))
  const boxes = [
    ...view().querySelectorAll<HTMLInputElement>(
      '[data-decisions-accept] input[type="checkbox"]',
    ),
  ]
  expect(boxes.map((box) => box.checked)).toEqual([false, false])
  expect(find<HTMLButtonElement>("[data-decisions-accept-send]", view()).disabled).toBe(
    true,
  )
})

it("moves focus to the next decision's Go after an answer goes", async () => {
  await open({ sessionId: "a" })
  await act(async () => find('[data-decisions-choice="No one"]', view()).click())
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  await act(async () => settle(10))
  const next = find('[data-decisions-decide="two"]', view())
  expect(next.contains(document.activeElement)).toBe(true)
  expect(document.activeElement?.hasAttribute("data-decisions-send")).toBe(true)
})

it("shows auto-pick's countdown and Wait for me beside the choices", async () => {
  const pauses: [string, string, boolean][] = []
  const decisions: DecisionSource = {
    decisions: async () => [
      {
        ask: ask("one", "easy"),
        askedAtMs: 0,
        outcome: { state: "waiting" },
        autoPick: { state: "due", atMs: 1_000 + 65_000 },
      },
    ],
    pauseAutoPick: async (sessionId, askId, paused) => {
      pauses.push([sessionId, askId, paused])
      return true
    },
  }
  await open({ sessionId: "a" }, decisions)
  await act(async () => settle(10))
  const line = find("[data-decisions-decide] [data-auto-pick-line]", view())
  expect(line.getAttribute("data-auto-pick-line")).toBe("due")
  await act(async () =>
    find<HTMLButtonElement>('[data-auto-pick-hold="pause"]', line).click(),
  )
  await act(async () => settle(10))
  expect(pauses).toEqual([["a", "one", true]])
})

const press = (key: string, more: KeyboardEventInit = {}) =>
  act(async () => {
    ;(document.activeElement ?? view()).dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, ...more }),
    )
  })

const inFrontAsk = () =>
  view().querySelector("[data-decisions-decide]")?.getAttribute("data-decisions-decide")

it("counts k / n and steps with J and K, without wrapping", async () => {
  await open({ sessionId: "a" }, undefined, { title: "Needs you" })
  expect(find("[data-decisions-of]", view()).textContent).toBe("1 / 2")
  expect(
    find<HTMLButtonElement>('[data-decisions-step="previous"]', view()).disabled,
  ).toBe(true)
  await press("j")
  expect(inFrontAsk()).toBe("two")
  expect(find("[data-decisions-of]", view()).textContent).toContain("2 / 2")
  expect(find<HTMLButtonElement>('[data-decisions-step="next"]', view()).disabled).toBe(
    true,
  )
  await press("j")
  expect(inFrontAsk()).toBe("two")
  await act(async () =>
    find<HTMLButtonElement>('[data-decisions-step="previous"]', view()).click(),
  )
  expect(inFrontAsk()).toBe("one")
})

it("picks a choice with its number or letter key and sends with ⌘↵", async () => {
  const source = await open({ sessionId: "a" })
  const checked = (label: string) =>
    find(`[data-decisions-choice="${label}"]`, view()).getAttribute("aria-checked")
  await press("2")
  expect(find("[data-decisions-noting]", view()).textContent).toBe("BNo one")
  await press("Escape")
  expect(view().querySelector("[data-decisions-noting]")).toBeNull()
  expect(checked("No one")).toBe("true")
  await press("a")
  await press("Escape")
  expect(checked("Yes one")).toBe("true")
  await press("b")
  await press("Escape")
  expect(checked("No one")).toBe("true")
  expect(
    find('[data-decisions-option="No one"]', view()).hasAttribute("data-picked"),
  ).toBe(true)
  expect(sends(source)).toEqual([])
  await press("Enter", { metaKey: true })
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a", text: "No one" })
})

it("[DPILL-002|test|page-reads-as-a-doc] reads as a doc: recommendation, context, the recommended option, then the others", async () => {
  await open({ sessionId: "b" })
  const brief = find("[data-decisions-brief]", view())
  const headings = [...brief.querySelectorAll("h4")].map((each) => each.textContent)
  expect(headings).toEqual(["Side by side"])
  expect(
    [...brief.querySelectorAll("[data-decisions-option]")].map((each) =>
      each.getAttribute("data-decisions-option"),
    ),
  ).toEqual(["Yes two", "No two"])
  expect(find("[data-decisions-compare]", brief).textContent).toContain("Can't undo")
})

it("[DPILL-003|test|pill-go-recommended] goes with the recommended option when nothing is picked", async () => {
  const source = await open({ sessionId: "a" })
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a", text: "Yes one" })
})

it("[DPILL-004|test|undo-sends-nothing] holds the answer with Undo, and Undo sends nothing", async () => {
  const source = await open({ sessionId: "a" }, undefined, { holdMs: 40 })
  await act(async () => find('[data-decisions-choice="No one"]', view()).click())
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  expect(find("[data-decisions-held]", view()).textContent).toBe("Sending No one")
  await act(async () => find<HTMLButtonElement>("[data-decisions-undo]", view()).click())
  await act(async () => waitMs(80))
  expect(sends(source)).toEqual([])
  expect(
    find('[data-decisions-choice="No one"]', view()).getAttribute("aria-checked"),
  ).toBe("true")
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  await act(async () => waitMs(80))
  expect(sends(source).map((call) => call[1])).toEqual([
    expect.objectContaining({ sessionId: "a", text: "No one", expectedAskId: "one" }),
  ])
})

it("[DPILL-005|test|replaced-during-hold] sends nothing when the ask is replaced during the hold", async () => {
  const source = await open({ sessionId: "a" }, undefined, { holdMs: 40 })
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  act(() =>
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 300, "needs-you", {
        ask: ask("three", "no"),
        revision: 2,
      }),
    }),
  )
  await act(async () => waitMs(80))
  expect(sends(source)).toEqual([])
})

it("[DPILL-005|test|close-releases] sends the held answer at once when the page closes", async () => {
  let closed = 0
  const source = await open({ sessionId: "a" }, undefined, {
    holdMs: 60_000,
    onClose: () => (closed += 1),
  })
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  expect(sends(source)).toEqual([])
  await act(async () => find<HTMLButtonElement>('[aria-label="Close"]', view()).click())
  await act(async () => settle(10))
  expect(closed).toBe(1)
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a", text: "Yes one" })
})

it("[DPILL-004|test|second-hold-sends-the-first] holding the next decision's answer sends the held one first", async () => {
  const source = await open({ sessionId: "a" }, undefined, { holdMs: 60_000 })
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  expect(sends(source)).toEqual([])
  await act(async () =>
    find<HTMLButtonElement>('[data-decisions-step="next"]', view()).click(),
  )
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  await act(async () => settle(10))
  expect(sends(source).map((call) => call[1])).toEqual([
    expect.objectContaining({ sessionId: "a", text: "Yes one", expectedAskId: "one" }),
  ])
  expect(find("[data-decisions-held]", view()).textContent).toBe("Sending Yes two")
})

it("lists each option's facts under it, and says what the agent recommends and why", async () => {
  await open({ sessionId: "b" })
  expect(
    view().querySelector('[data-decisions-option="Yes two"] [data-decisions-facts]'),
  ).not.toBeNull()
  expect(find("[data-decisions-reason]", view()).textContent).toBe("Why yes on two.")
})

it("[WINASK-003|test|words-back] gives own words back in their field on Change, and to the chat's message box when an option replaces them", async () => {
  const index = testIndex()
  const field = (key: string) => ({
    key,
    prompt: `Which ${key}?`,
    multiSelect: false,
    freeText: true,
    required: false,
    options: [{ value: `${key}-a`, label: `${key} A` }],
  })
  const source = fakeSource({
    ...index,
    sessions: index.sessions.map((session) =>
      session.id === "a"
        ? summary("a", "desktop", 100, "needs-you", {
            questions: [
              {
                key: "k1",
                executionId: "e1",
                questionId: "q1",
                message: "Two things",
                questions: [field("scope"), field("when")],
              },
            ],
          })
        : session,
    ),
  })
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
          <DecisionsProvider source={undefined}>
            <DecisionAnswersProvider>
              <DecisionsHost
                host="browser"
                surface="browser"
                open
                on={{ sessionId: "a" }}
                onClose={() => {}}
              />
            </DecisionAnswersProvider>
          </DecisionsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  const first = JSON.stringify(["k1", "scope"])
  const page = () => find(`[data-decisions-decide='${first}']`, view())
  await act(async () => find<HTMLElement>("[data-decisions-choice-own]", page()).click())
  const input = find<HTMLInputElement>("[data-decisions-own]", page())
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      "Only the API",
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", page()).click())
  await act(async () =>
    find<HTMLElement>(`[data-decisions-row='${first}']`, view()).click(),
  )
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-change]", page()).click(),
  )
  expect(find<HTMLInputElement>("[data-decisions-own]", page()).value).toBe(
    "Only the API",
  )
  await act(async () => find("[data-decisions-send]", page()).focus())
  await press("a")
  expect(page().querySelector("[data-decisions-own]")).toBeNull()
  expect(selectComposerDraft(store.getState(), "a")?.text).toBe("Only the API")
})

async function typeInto(field: HTMLInputElement, words: string) {
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, words)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

it("[DPILL-008|test|pick-with-note] holds the label and the note as one answer, and Esc keeps the pick and the note", async () => {
  const source = await open({ sessionId: "a" })
  await press("b")
  await typeInto(
    find<HTMLInputElement>('[data-decisions-own="note"]', view()),
    "  only on staging ",
  )
  await press("Escape")
  expect(
    find('[data-decisions-choice="No one"]', view()).getAttribute("aria-checked"),
  ).toBe("true")
  expect(find("[data-decisions-note]", view()).textContent).toBe("  only on staging ")
  await press("b")
  expect(find<HTMLInputElement>('[data-decisions-own="note"]', view()).value).toBe(
    "  only on staging ",
  )
  await press("Enter")
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({
    sessionId: "a",
    text: "No one. only on staging",
    expectedAskId: "one",
  })
  expect(sends(source)[0]?.[1]).not.toHaveProperty("returnsAsk", true)
})

it("[DPILL-008|test|note-for-an-ask-that-left] keeps a note with its ask: when the ask leaves, the next ask starts without it", async () => {
  const source = await open({ sessionId: "a" })
  await press("b")
  await typeInto(
    find<HTMLInputElement>('[data-decisions-own="note"]', view()),
    "for one only",
  )
  act(() =>
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 300, "idle", { revision: 2 }),
    }),
  )
  await act(async () => settle(10))
  expect(
    view()
      .querySelector("[data-decisions-decide]")
      ?.getAttribute("data-decisions-decide"),
  ).toBe("two")
  expect(view().querySelector("[data-decisions-own]")).toBeNull()
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  await act(async () => settle(10))
  expect(sends(source).map((call) => call[1])).toEqual([
    expect.objectContaining({ sessionId: "b", text: "Yes two", expectedAskId: "two" }),
  ])
})

it("[DPILL-009|test|rethink-from-pill] R opens Rethink, and Send holds it as a return of the ask", async () => {
  const source = await open({ sessionId: "a" }, undefined, { holdMs: 40 })
  await press("r")
  const field = find<HTMLInputElement>('[data-decisions-own="rethink"]', view())
  expect(field.value).toBe("")
  expect(field.placeholder).toBe("What is wrong with the question?")
  await typeInto(field, "we already ship on Fridays")
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  expect(find("[data-decisions-held]", view()).textContent).toBe(
    "Sending back we already ship on Fridays",
  )
  await act(async () => waitMs(80))
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({
    sessionId: "a",
    text: "we already ship on Fridays",
    expectedAskId: "one",
    returnsAsk: true,
  })
  expect(view().querySelector("[data-decisions-failure]")).toBeNull()
  expect(
    view()
      .querySelector("[data-decisions-decide]")
      ?.getAttribute("data-decisions-decide"),
  ).toBe("two")
  const back = find('[data-decisions-answered="sent-back"]', view())
  expect(back.previousElementSibling?.textContent).toBe("Sent back")
  expect(back.textContent).toContain("we already ship on Fridays")
})

it("[DPILL-009|test|empty-rethink-refused] sends no Rethink without words, and Esc drops it", async () => {
  const source = await open({ sessionId: "a" })
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-rethink]", view()).click(),
  )
  expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(true)
  await press("Enter")
  await act(async () => settle(10))
  expect(sends(source)).toEqual([])
  await press("Escape")
  expect(view().querySelector("[data-decisions-own]")).toBeNull()
  expect(
    find(".decision-pill-go-words", find("[data-decisions-send]", view())).textContent,
  ).toBe("Go with Yes one")
})

it("[DPILL-010|test|assumptions-shown] [DPILL-009|test|rethink-from-assumption] lists each assumption with its basis, and Not true starts a Rethink quoting it", async () => {
  const source = await open({ sessionId: "a" })
  act(() =>
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 100, "needs-you", {
        ask: {
          ...ask("one", "easy"),
          assumptions: [
            { text: "The deploy freeze ended", basis: "guess" },
            { text: "Tests pass on main", basis: "fact" },
          ],
        },
        revision: 2,
      }),
    }),
  )
  await act(async () => settle(10))
  const rows = [...view().querySelectorAll("[data-decisions-assumption]")]
  expect(rows.map((row) => row.textContent)).toEqual([
    expect.stringContaining("The deploy freeze ended"),
    expect.stringContaining("Tests pass on main"),
  ])
  expect(rows[0]?.textContent).toContain("A guess")
  expect(rows[1]?.textContent).toContain("Found by the agent")
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-not-true]", rows[0] as HTMLElement).click(),
  )
  expect(find<HTMLInputElement>('[data-decisions-own="rethink"]', view()).value).toBe(
    "“The deploy freeze ended” isn't true. ",
  )
  expect(find<HTMLButtonElement>("[data-decisions-send]", view()).disabled).toBe(false)
})

it("[DPILL-011|test|open-in-chat] Open chat closes Decisions and opens the asking chat", async () => {
  let closed = 0
  const source = await open({ sessionId: "a" }, undefined, {
    onClose: () => (closed += 1),
  })
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-open-chat]", view()).click(),
  )
  await act(async () => settle(10))
  expect(closed).toBe(1)
  expect(paneIds(source.store.getState().workspace.panes)).toContain("a")
})

it("[DPILL-008|test|pick-with-note] Esc in the pill's field goes back to the options and leaves Decisions open", async () => {
  let closed = 0
  await open({ sessionId: "a" }, undefined, { onClose: () => (closed += 1) })
  await press("b")
  await press("Escape", { cancelable: true })
  expect(closed).toBe(0)
  expect(view().querySelector("[data-decisions-own]")).toBeNull()
  await press("r")
  await press("Escape", { cancelable: true })
  expect(closed).toBe(0)
  expect(view().querySelector("[data-decisions-own]")).toBeNull()
  await press("Escape", { cancelable: true })
  expect(closed).toBe(1)
})

it("[DPILL-009|test|rethink-from-pill] counts a long Rethink as sent when the gateway keeps only its first 1024 bytes", async () => {
  const source = await open({ sessionId: "a" })
  await press("r")
  await typeInto(
    find<HTMLInputElement>('[data-decisions-own="rethink"]', view()),
    "x".repeat(1500),
  )
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({ returnsAsk: true })
  expect(view().querySelector("[data-decisions-failure]")).toBeNull()
  expect(find('[data-decisions-answered="sent-back"]', view())).toBeTruthy()
})
