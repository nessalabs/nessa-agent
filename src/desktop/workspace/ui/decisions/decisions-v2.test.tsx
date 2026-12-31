// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { followWorkspace, loadWorkspace } from "../../adapters/store/commands"
import { fakeSource, settle, summary, testIndex, testStore } from "../../testing"
import type {
  DecisionInsightsSource,
  DecisionSource,
  DecisionsCallSource,
} from "../../application/ports"
import { fixtureCatalog } from "../../adapters/in-memory/fixture-catalog"
import { workspaceActions } from "../../adapters/store/slice"
import type { ModelCatalog } from "../../../model/model-catalog"
import { sampleDecisionInsights } from "../../adapters/in-memory/sample-decision-insights"
import {
  callIdle,
  callNext,
  type CallAct,
  type CallActAnswer,
  type CallEvent,
  type CallNotice,
  type CallState,
} from "../../model/decisions-call"
import {
  emptyHelperQueue,
  type HelperNote,
  type HelperQueue,
  type ProjectRule,
  type ProjectRulesList,
  type ReasonAnswer,
  type ShownAnyway,
} from "../../model/decision-insights"
import type { OwnerAsk } from "../../model/workspace-index"
import type { MachineFoldersSource } from "../../../folder-picker/application/ports"
import { sampleMachineFolders } from "../../../folder-picker/testing"
import { MachineFoldersContext } from "../../../folder-picker/ui/machine-folders-context"
import { DictationProvider } from "../../../dictation"
import { sampleDictation } from "../../../../dictation/fixture/sample-dictation"
import { DecisionsProvider, useDecisions } from "../chrome/decisions-source"
import { DecisionAnswersProvider } from "./decision-answers"
import { DecisionPortsProvider, useInsights, useProjectRulesRead } from "./decision-ports"
import { resetReasonsAsked } from "./decision-reason"
import { DecisionsHost } from "./decisions-opening"
import { resetOverviewProject } from "./decisions-view"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Element.prototype.scrollIntoView = () => {}
  resetReasonsAsked()
  resetOverviewProject()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const ask = (askId: string, undo: "easy" | "costly"): OwnerAsk => ({
  askId,
  question: `Question ${askId}?`,
  choices: [
    { label: `Yes ${askId}`, consequence: "It goes ahead.", undo },
    { label: `No ${askId}`, consequence: "It stops.", undo },
  ],
  recommended: 0,
  reason: `Why yes on ${askId}.`,
  assumptions: [
    { text: "Order matters.", basis: "rule", rule: { id: "keep-order", rev: 1 } },
    { text: "A refund can wait.", basis: "guess" },
  ],
})

class FakeCall implements DecisionsCallSource {
  state: CallState = callIdle
  told: CallNotice[] = []
  private handler: ((act: CallAct) => CallActAnswer) | undefined
  private listeners = new Set<() => void>()
  start = vi.fn(() => {
    this.apply({ kind: "connecting" })
    this.apply({ kind: "live", atMs: 0 })
    return Promise.resolve("started" as const)
  })
  end = vi.fn(() => this.apply({ kind: "ended" }))
  read = () => this.state
  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }
  onAct = (handler: (act: CallAct) => CallActAnswer) => {
    this.handler = handler
    return () => {
      if (this.handler === handler) this.handler = undefined
    }
  }
  tell = (notice: CallNotice) => {
    this.told.push(notice)
  }
  act(act: CallAct): CallActAnswer | undefined {
    return this.handler?.(act)
  }
  apply(event: CallEvent) {
    this.state = callNext(this.state, event)
    this.listeners.forEach((listener) => listener())
  }
}

function insightsWithRule(): DecisionInsightsSource {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const listeners = new Set<() => void>()
  let rules: readonly ProjectRule[] = [
    { id: "keep-order", rev: 1, text: "Keep the order of events.", source: "" },
  ]
  return {
    ...sample,
    subscribe: (listener) => {
      listeners.add(listener)
      const off = sample.subscribe(listener)
      return () => {
        listeners.delete(listener)
        off()
      }
    },
    changeRule: (_projectId, change) => {
      if (change.kind === "confirm") {
        rules = [
          ...rules,
          {
            id: `rule-${rules.length}`,
            rev: 1,
            text: change.text,
            source: "",
            ...(change.from ? { from: change.from } : {}),
          },
        ]
        listeners.forEach((listener) => listener())
      } else if (change.kind === "edit") {
        rules = rules.map((each) =>
          each.id === change.ruleId
            ? { ...each, rev: each.rev + 1, text: change.text }
            : each,
        )
        listeners.forEach((listener) => listener())
      }
      return Promise.resolve("done")
    },
    rules: (projectId) =>
      projectId === "desktop"
        ? Promise.resolve({ rules, truncated: false })
        : sample.rules(projectId),
  }
}

async function open({
  undo = "easy",
  call,
  insights,
  holdMs = 0,
  confirms = true,
  extra = [],
  customSessions,
  catalog,
  folders,
  landed,
}: {
  undo?: "easy" | "costly"
  call?: DecisionsCallSource
  insights?: DecisionInsightsSource
  holdMs?: number
  confirms?: boolean
  extra?: readonly { readonly sessionId: string; readonly askId: string }[]
  customSessions?: readonly ReturnType<typeof summary>[]
  catalog?: ModelCatalog
  folders?: MachineFoldersSource
  landed?: Promise<void>
} = {}) {
  const dictation = sampleDictation({ landed })
  const index = testIndex()
  const sessions = customSessions ?? [
    ...index.sessions.map((session) =>
      session.id === "a"
        ? summary("a", "desktop", 100, "needs-you", { ask: ask("one", undo) })
        : session.id === "b"
          ? summary("b", "desktop", 200, "needs-you", { ask: ask("two", "easy") })
          : session,
    ),
    ...extra.map(({ sessionId, askId }, at) =>
      summary(sessionId, "desktop", 300 + at * 100, "needs-you", {
        ask: ask(askId, "easy"),
      }),
    ),
  ]
  const source = fakeSource({ ...index, sessions })
  const records: DecisionSource = {
    decisions: async (sessionId) => {
      decisionReads += 1
      const item = sessions.find((row) => row.id === sessionId)?.ask
      const sent = source.calls
        .filter((each) => each[0] === "send")
        .map(([, message]) => message as { sessionId: string; text: string })
        .filter((message) => message.sessionId === sessionId)
        .at(-1)
      if (!item || !sent || !confirms) return []
      return [
        {
          ask: item,
          askedAtMs: 1,
          outcome: {
            state: "decided" as const,
            settledBy: "session" as const,
            atMs: 2,
            text: sent.text.trim(),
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
  if (catalog)
    store.dispatch(workspaceActions.catalogListed({ gatewayId: "local", catalog }))
  showHost = async (shown: boolean) => {
    await act(async () =>
      root.render(
        <Provider store={store}>
          <MachineFoldersContext.Provider value={folders}>
            <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
              <DecisionsProvider source={records}>
                <ChatBehind />
                <DecisionPortsProvider insights={insights} call={call}>
                  <DictationProvider dictation={dictation}>
                    <DecisionAnswersProvider holdMs={holdMs}>
                      <DecisionsHost
                        host="browser"
                        surface="browser"
                        open={shown}
                        on={{ sessionId: "a" }}
                        onClose={() => {}}
                        title="Decisions"
                      />
                    </DecisionAnswersProvider>
                  </DictationProvider>
                </DecisionPortsProvider>
              </DecisionsProvider>
            </ClockProvider>
          </MachineFoldersContext.Provider>
        </Provider>,
      ),
    )
    await act(async () => settle(10))
  }
  await showHost(true)
  return source
}

let decisionReads = 0

function ChatBehind() {
  useDecisions("a")
  return null
}
let showHost: (shown: boolean) => Promise<void> = async () => {}

function find<T extends Element = HTMLElement>(selector: string): T {
  const found = document.querySelector<T>(selector)
  if (!found) throw new Error(`nothing matches ${selector}`)
  return found
}

const sends = (source: ReturnType<typeof fakeSource>) =>
  source.calls.filter((call) => call[0] === "send")

async function press(key: string) {
  await act(async () => {
    find("[data-decisions-view]").dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }),
    )
  })
}

async function click(selector: string) {
  await act(async () => find(selector).click())
  await act(async () => settle(10))
}

async function openHelper(part?: string) {
  await click("[data-decisions-helper-open]")
  if (part) await click(`[data-decisions-helper-line="${part}"]`)
}

async function pick(projectId: string) {
  const menu = find("[data-decisions-rule-project]")
  await act(async () => {
    menu.focus()
    menu.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  await click(`[role="menuitemradio"][data-value="${projectId}"]`)
}

async function type(selector: string, text: string) {
  const field = find<HTMLInputElement>(selector)
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      text,
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

it("[DSCR-001|test|talk-through] Talk through and V start one call over the queue; the pill shows it, and End or V ends it", async () => {
  const call = new FakeCall()
  await open({ call })
  expect(document.querySelector("[data-decision-talk]")).toBeNull()
  await click("[data-decisions-talk-through]")
  expect(call.start).toHaveBeenCalledTimes(1)
  expect(find("[data-decision-pill]").dataset.decisionPill).toBe("talk")
  expect(find("[data-decisions-talk-through]").getAttribute("aria-pressed")).toBe("true")
  expect(call.told.at(-1)).toMatchObject({ kind: "showing", askId: "one" })
  await click("[data-decisions-end-call]")
  expect(call.end).toHaveBeenCalledTimes(1)
  expect(find("[data-decision-pill]").dataset.decisionPill).toBe("choose")
  await press("v")
  expect(call.start).toHaveBeenCalledTimes(2)
  await press("v")
  expect(call.end).toHaveBeenCalledTimes(2)
})

it("[DSCR-001|test|talk-through] reconciles asks added or answered elsewhere while the call is connecting", async () => {
  const call = new FakeCall()
  call.start = vi.fn(() => {
    call.apply({ kind: "connecting" })
    return Promise.resolve("started" as const)
  })
  const source = await open({ call })
  await click("[data-decisions-talk-through]")
  await act(async () => {
    source.emit({
      kind: "session",
      session: {
        ...summary("c", "desktop", 300, "needs-you", { ask: ask("three", "easy") }),
        revision: 2,
      },
    })
    source.emit({
      kind: "session",
      session: {
        ...summary("b", "desktop", 350, "idle"),
        revision: 2,
      },
    })
  })
  await act(async () => {
    call.apply({ kind: "live", atMs: 0 })
  })
  expect(call.told).toContainEqual(
    expect.objectContaining({
      kind: "added",
      askId: "three",
      brief: expect.stringContaining("1. Yes three [recommended, undo: easy]"),
    }),
  )
  expect(call.told).toContainEqual(
    expect.objectContaining({
      kind: "answered-elsewhere",
      askId: "two",
    }),
  )
  await act(async () => {
    source.emit({
      kind: "session",
      session: {
        ...summary("b", "desktop", 400, "needs-you", { ask: ask("four", "costly") }),
        revision: 3,
      },
    })
  })
  expect(call.told).toContainEqual(
    expect.objectContaining({
      kind: "added",
      askId: "four",
      brief: expect.stringContaining("1. Yes four [recommended, undo: costly]"),
    }),
  )
})

it("[DSCR-003|test|voice-sends-easy-only] the voice fills a pick and sends it through the hold only when it is easy to undo, and undo takes it back", async () => {
  const call = new FakeCall()
  const source = await open({ call, holdMs: 60_000 })
  await click("[data-decisions-talk-through]")
  expect(call.act({ kind: "send", askId: "one" })).toBe("nothing-filled")
  let answer: CallActAnswer | undefined
  await act(async () => {
    answer = call.act({ kind: "fill", askId: "one", choice: 1, note: "keep it small" })
  })
  expect(answer).toBe("filled")
  expect(find("[data-talk]").dataset.talk).toBe("filled")
  expect(find(".decisions-talk-send").textContent).toContain("No one")
  await act(async () => {
    answer = call.act({ kind: "send", askId: "one" })
  })
  expect(answer).toBe("held")
  expect(find("[data-talk]").dataset.talk).toBe("held")
  expect(find("[data-decisions-held]").textContent).toContain("Sending")
  expect(find("[data-decisions-held]").textContent).not.toContain("Sent")
  await act(async () => {
    call.act({ kind: "fill", askId: "two", choice: 0 })
  })
  await act(async () => {
    answer = call.act({ kind: "send", askId: "two" })
  })
  expect(answer).toBe("locked")
  await act(async () => {
    answer = call.act({ kind: "undo", askId: "two" })
  })
  expect(answer).toBe("nothing-held")
  await act(async () => {
    answer = call.act({ kind: "undo", askId: "one" })
  })
  expect(answer).toBe("undone")
  expect(sends(source)).toEqual([])
  expect(call.told.filter((each) => each.kind !== "showing")).toEqual([])
})

it("[DSCR-012|test|rethink-mic] a spoken Rethink while an answer is held is refused and leaves the hold as it was", async () => {
  const call = new FakeCall()
  const source = await open({ call, holdMs: 60_000 })
  await click("[data-decisions-talk-through]")
  await act(async () => {
    call.act({ kind: "fill", askId: "one", choice: 1 })
  })
  await act(async () => {
    call.act({ kind: "send", askId: "one" })
  })
  let answer: CallActAnswer | undefined
  await act(async () => {
    answer = call.act({ kind: "rethink", askId: "one", reason: "It is Monday." })
  })
  expect(answer).toBe("locked")
  expect(find("[data-talk]").dataset.talk).toBe("held")
  expect(sends(source)).toEqual([])
})

it("[DSCR-001|test|talk-through] the call opening a decision from the Overview brings the queue back with that decision in front", async () => {
  const call = new FakeCall()
  await open({ call, insights: insightsWithRule() })
  await click("[data-decisions-talk-through]")
  await click('[data-decisions-place="overview"]')
  expect(document.querySelector("[data-decisions-decide]")).toBeNull()
  let answer: CallActAnswer | undefined
  await act(async () => {
    answer = call.act({ kind: "open", askId: "two" })
  })
  await act(async () => settle(10))
  expect(answer).toBe("opened")
  expect(find("[data-decisions-decide]").dataset.decisionsDecide).toBe("two")
  await click("[data-decisions-accept-all]")
  expect(document.querySelector("[data-decisions-decide]")).toBeNull()
  await act(async () => {
    answer = call.act({ kind: "open", askId: "one" })
  })
  await act(async () => settle(10))
  expect(answer).toBe("opened")
  expect(find("[data-decisions-decide]").dataset.decisionsDecide).toBe("one")
})

it("[DSCR-001|test|talk-through] closing Decisions ends its call, so a later chat call is the only one", async () => {
  const call = new FakeCall()
  await open({ call })
  await click("[data-decisions-talk-through]")
  expect(call.end).not.toHaveBeenCalled()
  await act(async () => root.unmount())
  expect(call.end).toHaveBeenCalledTimes(1)
  root = createRoot(host)
})

it("[DSCR-003|test|voice-sends-easy-only] a hold the person makes or undoes on screen is told to the call", async () => {
  const call = new FakeCall()
  await open({ call, holdMs: 60_000 })
  await click("[data-decisions-talk-through]")
  await act(async () => {
    call.act({ kind: "fill", askId: "one", choice: 1 })
  })
  await click(".decisions-talk-send")
  expect(call.told.at(-1)).toMatchObject({ kind: "held", askId: "one" })
  await click("[data-decisions-undo]")
  expect(call.told.at(-1)).toEqual({ kind: "undone", askId: "one" })
})

it("[DSCR-003|test|voice-sends-easy-only] the call hears Sent only once the answer is confirmed, and Not sent when it fails", async () => {
  const call = new FakeCall()
  const source = await open({ call })
  await click("[data-decisions-talk-through]")
  source.hold("send")
  await act(async () => {
    call.act({ kind: "fill", askId: "one", choice: 1 })
  })
  await act(async () => {
    call.act({ kind: "send", askId: "one" })
  })
  await act(async () => settle(20))
  expect(sends(source)).toHaveLength(1)
  expect(call.told.filter((each) => each.kind !== "showing")).toEqual([])
  await act(async () => source.release("send"))
  await act(async () => settle(20))
  expect(call.told.filter((each) => each.kind === "sent")).toEqual([
    { kind: "sent", askId: "one" },
  ])
  source.refuse("send", "agent-not-configured")
  await act(async () => {
    call.act({ kind: "fill", askId: "two", choice: 0 })
  })
  await act(async () => {
    call.act({ kind: "send", askId: "two" })
  })
  await act(async () => settle(20))
  expect(
    call.told.filter((each) => each.kind === "sent" || each.kind === "not-sent"),
  ).toEqual([
    { kind: "sent", askId: "one" },
    { kind: "not-sent", askId: "two" },
  ])
})

it("[DSCR-003|test|voice-sends-easy-only] when it is unclear whether the answer arrived, the call is told nothing yet", async () => {
  const call = new FakeCall()
  await open({ call, confirms: false })
  await click("[data-decisions-talk-through]")
  await act(async () => {
    call.act({ kind: "fill", askId: "one", choice: 1 })
  })
  await act(async () => {
    call.act({ kind: "send", askId: "one" })
  })
  await act(async () => settle(20))
  expect(
    call.told.filter((each) => each.kind === "sent" || each.kind === "not-sent"),
  ).toEqual([])
})

it("[DSCR-003|test|voice-sends-easy-only] a hard-to-undo pick is only filled by voice; the person sends it", async () => {
  const call = new FakeCall()
  const source = await open({ call, undo: "costly" })
  await click("[data-decisions-talk-through]")
  await act(async () => {
    call.act({ kind: "fill", askId: "one", choice: 0 })
  })
  let answer: CallActAnswer | undefined
  await act(async () => {
    answer = call.act({ kind: "send", askId: "one" })
  })
  expect(answer).toBe("easy-only")
  expect(sends(source)).toEqual([])
  await click(".decisions-talk-send")
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a", text: "Yes one" })
})

it("[DSCR-003|test|voice-sends-easy-only] a pick the person makes during a call keeps the normal pill, with its note and Send", async () => {
  const call = new FakeCall()
  const source = await open({ call })
  await click("[data-decisions-talk-through]")
  await act(async () => {
    find("[data-decisions-view]").dispatchEvent(
      new KeyboardEvent("keydown", { key: "b", bubbles: true, cancelable: true }),
    )
  })
  expect(document.querySelector('[data-decision-pill="talk"]')).toBeNull()
  await click("[data-decisions-send]")
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a" })
})

it("[DSCR-004|test|transcript-toggle] the transcript opens as a column beside the page from the pill, with what was said", async () => {
  const call = new FakeCall()
  await open({ call })
  await click("[data-decisions-talk-through]")
  await act(async () =>
    call.apply({ kind: "line", line: { who: "you", text: "The queue." } }),
  )
  const toggle = find("[data-decisions-transcript-toggle]")
  expect(toggle.getAttribute("aria-expanded")).toBe("false")
  expect(document.querySelector("[data-decisions-transcript]")).toBeNull()
  await click("[data-decisions-transcript-toggle]")
  expect(find("[data-decisions-transcript-toggle]").getAttribute("aria-expanded")).toBe(
    "true",
  )
  expect(find("[data-decisions-transcript]").textContent).toContain("The queue.")
  expect(find(".decisions-view-sheet").dataset.transcript).toBe("open")
})

it("[DSCR-005|test|why-against-recommendation] after an answer against the recommendation is sent, it asks why, saves the reason, and offers to make it a rule", async () => {
  const insights = insightsWithRule()
  const explain = vi.spyOn(insights, "explain")
  const changeRule = vi.spyOn(insights, "changeRule")
  await open({ insights })
  await click('[data-decisions-choice="No one"]')
  await click("[data-decisions-send]")
  await act(async () => settle(20))
  const why = find<HTMLInputElement>("[data-decisions-why]")
  expect(document.activeElement).toBe(why)
  expect(why.placeholder).toBe("Why B? (optional, helps the decision helper learn)")
  await type("[data-decisions-why]", "Stopping is cheaper today.")
  await click("[data-decisions-why-save]")
  expect(explain).toHaveBeenCalledWith("a", "one", "Stopping is cheaper today.")
  expect(find("[data-decisions-reason-step]").dataset.decisionsReasonStep).toBe("offer")
  await click("[data-decisions-make-rule]")
  expect(changeRule).toHaveBeenCalledWith("desktop", {
    kind: "confirm",
    text: "Stopping is cheaper today.",
    from: { askId: "one" },
  })
  expect(find("[data-decisions-reason-saved]").textContent).toContain("Rule added to")
})

it("[DSCR-005|test|why-against-recommendation] when the helper's settings cannot be read, it asks nothing and the next answer can still be asked about", async () => {
  const insights = insightsWithRule()
  const read = insights.read
  insights.read = () => Promise.reject(new Error("offline"))
  await open({ insights })
  await click('[data-decisions-choice="No one"]')
  await click("[data-decisions-send]")
  await act(async () => settle(20))
  expect(document.querySelector("[data-decisions-why]")).toBeNull()
  insights.read = read
  await click('[data-decisions-choice="No two"]')
  await click("[data-decisions-send]")
  await act(async () => settle(20))
  expect(document.querySelector("[data-decisions-why]")).not.toBeNull()
})

it("[DSCR-005|test|why-against-recommendation] going with the recommendation asks nothing", async () => {
  await open({ insights: insightsWithRule() })
  await click("[data-decisions-send]")
  await act(async () => settle(20))
  expect(document.querySelector("[data-decisions-why]")).toBeNull()
})

it("[DSCR-005|test|why-against-recommendation] picking another option and then using Accept all asks nothing, since the recommendation was sent", async () => {
  const insights = insightsWithRule()
  await open({ insights })
  await click('[data-decisions-choice="No one"]')
  await click("[data-decisions-accept-all]")
  await click("[data-decisions-accept-send]")
  await act(async () => settle(20))
  expect(document.querySelector("[data-decisions-why]")).toBeNull()
})

it("[DSCR-005|test|why-against-recommendation] a spoken reason that lands late joins the typed one, and Save waits for it", async () => {
  let land = () => {}
  const landed = new Promise<void>((resolve) => {
    land = resolve
  })
  const insights = insightsWithRule()
  let finish = (_answer: ReasonAnswer) => {}
  const explain = vi.spyOn(insights, "explain").mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = resolve
      }),
  )
  await open({ insights, landed })
  await click('[data-decisions-choice="No one"]')
  await click("[data-decisions-send]")
  await act(async () => settle(20))
  await type("[data-decisions-why]", "Stopping is cheaper.")
  const reasonMic = "[data-decisions-reason-step] [data-speak]"
  const save = () => find<HTMLButtonElement>("[data-decisions-why-save]")
  await click(reasonMic)
  expect(save().disabled).toBe(true)
  await click(reasonMic)
  expect(save().disabled).toBe(true)
  await act(async () => land())
  await act(async () => settle(10))
  expect(find<HTMLInputElement>("[data-decisions-why]").value).toBe(
    "Stopping is cheaper. It is Monday, not Friday.",
  )
  expect(save().disabled).toBe(false)
  await click("[data-decisions-why-save]")
  expect(explain).toHaveBeenCalledWith(
    "a",
    "one",
    "Stopping is cheaper. It is Monday, not Friday.",
  )
  expect(find<HTMLButtonElement>(reasonMic).disabled).toBe(true)
  await act(async () => finish("saved"))
})

it("[DSCR-005|test|why-against-recommendation] closing and reopening Decisions does not ask why again about an answer already asked about", async () => {
  await open({ insights: insightsWithRule() })
  await click('[data-decisions-choice="No one"]')
  await click("[data-decisions-send]")
  await act(async () => settle(20))
  await type("[data-decisions-why]", "Stopping is cheaper today.")
  await click("[data-decisions-why-save]")
  await showHost(false)
  await showHost(true)
  await act(async () => settle(20))
  expect(document.querySelector("[data-decisions-why]")).toBeNull()
})

it("[DSCR-005|test|why-against-recommendation] a half-typed reason survives leaving the page and coming back", async () => {
  await open({ insights: insightsWithRule() })
  await click('[data-decisions-choice="No one"]')
  await click("[data-decisions-send]")
  await act(async () => settle(20))
  await type("[data-decisions-why]", "Stopping is cheaper")
  await click('[data-decisions-place="overview"]')
  await click('[data-decisions-place="queue"]')
  await act(async () => settle(20))
  expect(find<HTMLInputElement>("[data-decisions-why]").value).toBe("Stopping is cheaper")
})

it("[DOVR-003|test|why-cap-per-session] asks why at most three times per window session and suppresses the fourth", async () => {
  const source = await open({
    insights: insightsWithRule(),
    extra: [
      { sessionId: "e", askId: "three" },
      { sessionId: "f", askId: "four" },
    ],
  })
  for (const askId of ["one", "two", "three"]) {
    await click(`[data-decisions-choice="No ${askId}"]`)
    await click("[data-decisions-send]")
    await act(async () => settle(20))
    expect(document.querySelector("[data-decisions-why]")).not.toBeNull()
    await click("[data-decisions-why-skip]")
  }
  await click('[data-decisions-choice="No four"]')
  await click("[data-decisions-send]")
  await act(async () => settle(20))
  expect(sends(source)).toHaveLength(4)
  expect(document.querySelector("[data-decisions-why]")).toBeNull()
})

it("[DSCR-009|test|overview] switching workspace with all-projects scope clears prior workspace Overview during reload and on failure", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const initial = await sample.read(null)
  const listeners = new Set<() => void>()
  let workspace = "org-alpha"
  let rejectNext: ((reason?: unknown) => void) | undefined
  const insights: DecisionInsightsSource = {
    ...sample,
    workspaceId: () => workspace,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    read: (projectId) => {
      if (workspace === "org-alpha") return Promise.resolve(initial)
      if (projectId !== null) return Promise.reject(new Error("unexpected scope"))
      return new Promise((_, reject) => {
        rejectNext = reject
      })
    },
  }
  await open({ insights })
  await click('[data-decisions-place="overview"]')
  await act(async () => settle(10))
  expect(find("[data-decisions-overview]").dataset.decisionsOverview).toBe("all")
  expect(find("[data-decisions-tiles]").textContent).toContain("Decided46")

  workspace = "org-beta"
  await act(async () => {
    listeners.forEach((listener) => listener())
  })
  expect(document.querySelector("[data-decisions-tiles]")).toBeNull()
  expect(find("[data-decisions-overview]").textContent).toContain(
    "Reading your decisions…",
  )

  await act(async () => {
    rejectNext?.(new Error("offline"))
    await settle(10)
  })
  expect(document.querySelector("[data-decisions-tiles]")).toBeNull()
  expect(find("[data-decisions-overview]").textContent).toContain(
    "Could not read your decisions.",
  )
})

it("[DSCR-009|test|overview] an unknown projectId scope stays project-scoped instead of labeling the overview All projects", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const base = await sample.read(null)
  const emptyTotals = {
    decided: 0,
    byYou: 0,
    byHelper: 0,
    against: 0,
    sentBack: 0,
    guessed: 0,
    predicted: 0,
    rules: 0,
  }
  const insights: DecisionInsightsSource = {
    ...sample,
    read: async (projectId) => {
      if (projectId === null) return base
      return {
        ...base,
        projectId,
        totals: emptyTotals,
        days: base.days.map((day) => ({ ...day, byYou: 0, byHelper: 0 })),
        projects: [],
        recent: [],
        proposals: [],
        guesses: [],
      }
    },
    rules: async () => ({ rules: [], truncated: false }),
  }
  await open({ insights })
  await click('[data-decisions-place="overview"]')
  await act(async () => settle(10))
  await click('[data-decisions-project-row="payments"] button')
  await act(async () => settle(10))
  expect(find("[data-decisions-overview]").dataset.decisionsOverview).toBe("payments")
  expect(find(".decisions-overview-title").textContent).toBe("payments")
  expect(find("[data-decisions-project-button]").textContent).toContain("payments")
  expect(find("[data-decisions-tiles]").textContent).toContain("Rules")
  expect(find("[data-decisions-overview]").textContent).toContain(
    "Nothing decided here yet.",
  )
  expect(document.querySelector("[data-decisions-projects]")).toBeNull()
})

it("[DSCR-009|test|overview] a rule edit saves against the revision it started from", async () => {
  const insights = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const changeRule = vi.spyOn(insights, "changeRule")
  await open({ insights })
  await click('[data-decisions-place="overview"]')
  await click('[data-decisions-project-row="payments"] button')
  const { rules: paymentRules } = await insights.rules("payments")
  const [rule] = paymentRules
  if (!rule) throw new Error("payments has no rule")
  const trigger = find(`[data-decisions-rule-menu="${rule.id}"]`)
  await act(async () => {
    trigger.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }))
    trigger.click()
  })
  const edit = [...document.querySelectorAll<HTMLElement>("[role=menuitem]")].find(
    (each) => each.textContent === "Edit",
  )
  await act(async () => edit?.click())
  await act(async () => settle(10))
  await act(async () => {
    await insights.changeRule("payments", {
      kind: "edit",
      ruleId: rule.id,
      baseRev: rule.rev,
      text: "Changed elsewhere.",
    })
  })
  await act(async () => settle(10))
  await type('[aria-label="Rule"]', "My edit.")
  await act(async () => {
    find('[aria-label="Rule"]').closest("form")?.requestSubmit()
  })
  await act(async () => settle(10))
  expect(changeRule).toHaveBeenLastCalledWith("payments", {
    kind: "edit",
    ruleId: rule.id,
    baseRev: rule.rev,
    text: "My edit.",
  })
  expect(await changeRule.mock.results.at(-1)?.value).toBe("stale")
  await act(async () => settle(10))
  expect(document.querySelector(".decisions-overview-edit")).toBeNull()
  expect(document.body.textContent).toContain("edit it again to change it")
})

it("[DSCR-006|test|rule-basis-read-live] an assumption names the rule it rests on, read from the project's rules, and a guess can become a rule", async () => {
  const insights = insightsWithRule()
  const changeRule = vi.spyOn(insights, "changeRule")
  await open({ insights })
  await act(async () => settle(10))
  const rows = [...document.querySelectorAll("[data-decisions-assumption]")]
  expect(rows[0]?.textContent).toContain("rule “Keep the order of events.”")
  expect(rows[0]?.getAttribute("data-rule-state")).toBe("current")
  expect(rows[1]?.textContent).toContain("A guess: no rule covers this")
  expect(rows[1]?.querySelectorAll("button")).toHaveLength(1)
  const trigger = find("[data-decisions-assumption-menu]")
  await act(async () => {
    trigger.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }))
    trigger.click()
  })
  await click("[data-decisions-assumption-rule]")
  expect(changeRule).toHaveBeenCalledWith("desktop", {
    kind: "confirm",
    text: "A refund can wait.",
    from: { askId: "one", assumption: 1 },
  })
  await act(async () => settle(10))
  const after = [...document.querySelectorAll("[data-decisions-assumption]")]
  expect(after[1]?.textContent).toContain("Now a rule")
})

it("[DSCR-009|test|overview] the Overview shows totals, a per-day chart with keyboard bars, and opens a project from the table", async () => {
  const insights = insightsWithRule()
  const setHelper = vi.spyOn(insights, "setHelper")
  await open({ insights })
  await click('[data-decisions-place="overview"]')
  await act(async () => settle(10))
  expect(find("[data-decisions-overview]").dataset.decisionsOverview).toBe("all")
  expect(find("[data-decisions-tiles]").textContent).toContain("Decided46")
  const bars = document.querySelectorAll<HTMLButtonElement>("[data-decisions-day]")
  expect(bars).toHaveLength(14)
  expect(bars[13]?.getAttribute("aria-label")).toMatch(
    /: 3 decided, 2 by you, 1 by the helper$/,
  )
  await act(async () => {
    bars[13]?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true }),
    )
  })
  expect(document.activeElement).toBe(bars[12])
  expect(find("[data-decisions-agreement]").textContent).toBe(
    "Guessed your choice in 34 of 40 decisions",
  )
  expect(
    find("[data-decisions-agreement]").parentElement?.querySelector("[aria-hidden]")
      ?.textContent,
  ).toBe("34 of 40 decisions")
  await click('[data-decisions-project-row="payments"] button')
  await act(async () => settle(10))
  expect(find("[data-decisions-overview]").dataset.decisionsOverview).toBe("payments")
  expect(document.querySelector("[data-decisions-helper]")).toBeNull()
  await openHelper()
  expect(document.activeElement?.textContent).toBe("Decision helper")
  expect(document.querySelector("[data-decisions-tiles]")).toBeNull()
  const line = (part: string) => find(`[data-decisions-helper-line="${part}"]`)
  expect(line("asks").textContent).toBe("New asksRead first, some sent back")
  expect(line("asks").tagName).toBe("SPAN")
  expect(document.querySelector("[data-decisions-helper-suggests]")).toBeNull()
  const scope = find("[data-decisions-helper-inherit]")
  await act(async () => {
    scope.focus()
    scope.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  await click('[role="menuitemradio"][data-value="own"]')
  expect(setHelper).toHaveBeenCalledWith("payments", { kind: "own" }, expect.any(Number))
  await act(async () => settle(10))
  expect(line("easy").getAttribute("aria-expanded")).toBe("false")
  expect(find("#decisions-helper-easy").hasAttribute("inert")).toBe(true)
  await click('[data-decisions-helper-line="easy"]')
  expect(find("#decisions-helper-easy").hasAttribute("inert")).toBe(false)
  expect(find("[data-decisions-helper-easy]").dataset.decisionsHelperEasy).toBe("wait")
  const easy = find<HTMLButtonElement>("[data-decisions-helper-easy]")
  await act(async () => {
    easy.focus()
    easy.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  const readBefore = decisionReads
  await click('[role="menuitemradio"][data-value="helper"]')
  expect(decisionReads).toBeGreaterThan(readBefore)
  expect(setHelper).toHaveBeenLastCalledWith(
    "payments",
    { kind: "setEasyChoices", easyChoices: "helper", easyAfterSeconds: 300 },
    expect.any(Number),
  )
  await act(async () => settle(10))
  expect(find("[data-decisions-helper-easy]").dataset.decisionsHelperEasy).toBe("helper")
  await act(async () => {
    find("[data-decisions-helper-after]").focus()
    find("[data-decisions-helper-after]").dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  await click('[role="menuitemradio"][data-value="3600"]')
  expect(setHelper).toHaveBeenLastCalledWith(
    "payments",
    { kind: "setEasyChoices", easyChoices: "helper", easyAfterSeconds: 3600 },
    expect.any(Number),
  )
  await act(async () => settle(10))
  expect(line("easy").textContent).toContain("Helper answers")
  await click('[data-decisions-helper-line="asks"]')
  expect(line("easy").getAttribute("aria-expanded")).toBe("false")
  await click('[data-decisions-helper-setting="sendBack"]')
  expect(setHelper).toHaveBeenLastCalledWith(
    "payments",
    { kind: "set", key: "sendBack", on: false },
    expect.any(Number),
  )
  await act(async () => settle(10))
  await click('[data-decisions-helper-setting="screen"]')
  await act(async () => settle(10))
  expect(line("asks").textContent).toContain("Straight to you")
  expect(line("easy").textContent).toContain("Picked after 1 hour")
  expect(document.querySelector('[data-decisions-helper-setting="sendBack"]')).toBeNull()
  await click("[data-decisions-back]")
  expect(document.activeElement).toBe(find("[data-decisions-helper-open]"))
  expect(find("[data-decisions-tiles]")).not.toBeNull()
})

it("[DSCR-007|test|project-filter-search] the project dropdown searches and picks a project, and Esc closes it", async () => {
  await open({ insights: insightsWithRule() })
  await click('[data-decisions-place="overview"]')
  await click("[data-decisions-project-button]")
  expect(find("[data-decisions-project-filter]").dataset.decisionsProjectFilter).toBe(
    "open",
  )
  await act(async () => {
    find("[data-decisions-project-filter]").dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
    )
  })
  expect(find("[data-decisions-project-filter]").dataset.decisionsProjectFilter).toBe("")
  expect(document.querySelector("[data-decisions-view]")).not.toBeNull()
})

it("[DSCR-010|test|helper-rows] answers the helper gave can be changed, and asks it sent back can be shown anyway", async () => {
  const insights = insightsWithRule()
  const showAnyway = vi.spyOn(insights, "showAnyway")
  await open({ insights })
  expect(find("[data-decisions-screening]").textContent).toBe(
    "The helper is reading 1 new ask",
  )
  expect(find("[data-decisions-helper-answered]").textContent).toContain(
    "Match the new receipts · Easy to undo",
  )
  await click("[data-decisions-helper-show]")
  expect(showAnyway).toHaveBeenCalledWith("helper-sample-lint", "helper-lint")
  expect(document.querySelector("[data-decisions-helper-returned]")).toBeNull()
})

const answeredAsk = (askId: string, sessionId = "a") => ({
  sessionId,
  askId,
  question: `Answered ${askId}?`,
  answer: "Yes",
  why: "A note says so.",
  atMs: 1,
})

const change = async (askId: string, words: string) => {
  await click(`[data-decisions-helper-change="${askId}"]`)
  await type("[data-decisions-change-input]", words)
  await click(".decisions-view-change-send")
  await act(async () => settle(10))
}

it("[DHLP-012|test|change-follows-its-decision] Change names the decision it follows, leaves the waiting question open, and moves focus on", async () => {
  const { source, tell } = controlled(
    {},
    { answered: [answeredAsk("h1"), answeredAsk("h2", "b")] },
  )
  const fake = await open({ insights: source })
  const waiting = document.querySelectorAll("[data-decisions-row]").length
  await change("h1", "  Keep the old layout ")
  expect(sends(fake).map(([, message]) => message)).toEqual([
    expect.objectContaining({
      sessionId: "a",
      text: "Change of plan: Keep the old layout\n\nAbout “Answered h1?”, answered “Yes”.",
      followUpOf: "h1",
    }),
  ])
  expect(sends(fake)[0]?.[1]).not.toHaveProperty("expectedAskId")
  expect(document.querySelectorAll("[data-decisions-row]")).toHaveLength(waiting)
  await tell({ answered: [answeredAsk("h2", "b")] })
  expect(find("[data-decisions-helper-changed]").textContent).toBe(
    "Your change is with the agent.",
  )
  expect(document.activeElement).toBe(find('[data-decisions-helper-change="h2"]'))
})

it("[DHLP-012|test|change-says-why-not] a change that cannot reach its chat says so and keeps the words", async () => {
  const { source } = controlled({}, { answered: [answeredAsk("h1", "deleted-chat")] })
  const fake = await open({ insights: source })
  await change("h1", "Keep it")
  expect(sends(fake)).toEqual([])
  expect(find("[data-decisions-helper-answered]").textContent).toContain(
    "That chat is archived or deleted, or the question is gone.",
  )
  expect(find<HTMLInputElement>("[data-decisions-change-input]").value).toBe("Keep it")
})

it("[DHLP-012|test|change-says-why-not] a refused change says so, and one sent after it is not held to it", async () => {
  const { source } = controlled({}, { answered: [answeredAsk("h1")] })
  const fake = await open({ insights: source })
  fake.refuse("send", "signed-out")
  await change("h1", "Keep it")
  const row = () => find("[data-decisions-helper-answered]").textContent
  expect(row()).toContain("That did not send. Try again.")
  expect(document.querySelector("[data-decisions-helper-changed]")).toBeNull()
  fake.refuse("send", undefined)
  await type("[data-decisions-change-input]", "Undo it")
  await click(".decisions-view-change-send")
  expect(row()).not.toContain("That did not send")
  expect(sends(fake)).toHaveLength(2)
})

it("[DHLP-012|test|change-retries-under-its-own-id] a change that may have arrived is sent again as the same message, also after Decisions was closed", async () => {
  const { source } = controlled({}, { answered: [answeredAsk("h1")] })
  const fake = await open({ insights: source })
  fake.refuse("send", "unavailable")
  await change("h1", "Keep it")
  expect(find("[data-decisions-helper-answered]").textContent).toContain(
    "It is not clear that arrived. Check the chat, or try again.",
  )
  await showHost(false)
  await showHost(true)
  expect(find("[data-decisions-helper-answered]").textContent).toContain(
    "It is not clear that arrived.",
  )
  fake.refuse("send", undefined)
  await change("h1", "Keep it")
  const ids = sends(fake).map(([, message]) => (message as { id: string }).id)
  expect(ids).toHaveLength(2)
  expect(new Set(ids).size).toBe(1)
})

it("[DSCR-010|test|helper-rows] Cmd+Enter while typing a change of plan does not answer the decision on the page", async () => {
  const source = await open({ insights: insightsWithRule(), holdMs: 60_000 })
  await click("[data-decisions-helper-change]")
  await type("[data-decisions-change-input]", "Keep the old layout")
  await act(async () => {
    find("[data-decisions-change-input]").dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "Enter",
        metaKey: true,
        bubbles: true,
        cancelable: true,
      }),
    )
  })
  await act(async () => settle(10))
  expect(document.querySelector("[data-decisions-undo]")).toBeNull()
  expect(sends(source)).toEqual([])
})

it("[DSCR-011|test|pill-folds] the pill folds to Decide on scroll down and opens on scroll up, a click, or a key", async () => {
  await open({ insights: insightsWithRule() })
  const scroller = find(".decisions-view-scroll")
  const scrollTo = async (y: number) =>
    act(async () => {
      scroller.scrollTop = y
      scroller.dispatchEvent(new Event("scroll"))
    })
  await scrollTo(200)
  expect(find(".decision-pill-dock").dataset.folded).toBe("true")
  await scrollTo(100)
  expect(find(".decision-pill-dock").dataset.folded).toBeUndefined()
  await scrollTo(300)
  await click("[data-decisions-unfold]")
  expect(find(".decision-pill-dock").dataset.folded).toBeUndefined()
  expect(document.activeElement?.closest(".decision-pill")).not.toBeNull()
  await scrollTo(500)
  await press("b")
  expect(find(".decision-pill-dock").dataset.folded).toBeUndefined()
})

it("[DSCR-011|test|pill-folds] a window without the new screens' sources keeps its pill as it was", async () => {
  await open()
  const scroller = find(".decisions-view-scroll")
  await act(async () => {
    scroller.scrollTop = 200
    scroller.dispatchEvent(new Event("scroll"))
  })
  expect(find(".decision-pill-dock").dataset.folded).toBeUndefined()
})

it("[DSCR-007|test|overview-filter] an answer still being held keeps its Undo in the Overview, and narrow windows switch places from the header", async () => {
  const source = await open({ insights: insightsWithRule(), holdMs: 60_000 })
  await click('[data-decisions-choice="No one"]')
  await click("[data-decisions-send]")
  await click('[data-decisions-place-narrow="overview"]')
  expect(document.querySelector("[data-decisions-tiles]")).not.toBeNull()
  await click("[data-decisions-held-elsewhere] [data-decisions-undo]")
  expect(document.querySelector("[data-decisions-held-elsewhere]")).toBeNull()
  expect(sends(source)).toEqual([])
  await click('[data-decisions-place-narrow="queue"]')
  expect(document.querySelector("[data-decisions-tiles]")).toBeNull()
})

it("[DSCR-007|test|overview-filter] a held answer keeps its Undo while another decision is in front, and only the page's own pill shows it when it is back", async () => {
  const source = await open({ holdMs: 60_000 })
  await click('[data-decisions-choice="No one"]')
  await click("[data-decisions-send]")
  await click('[data-decisions-row="two"]')
  expect(find("[data-decisions-decide]").dataset.decisionsDecide).toBe("two")
  expect(document.querySelector("[data-decisions-held-elsewhere]")).not.toBeNull()
  await click('[data-decisions-row="one"]')
  expect(document.querySelector("[data-decisions-held-elsewhere]")).toBeNull()
  expect(document.querySelectorAll("[data-decisions-undo]")).toHaveLength(1)
  await click("[data-decisions-undo]")
  expect(sends(source)).toEqual([])
})

it("[DSCR-012|test|rethink-mic] Rethink takes the person's spoken words into its field", async () => {
  await open()
  await click("[data-decisions-rethink]")
  await click("[data-speak]")
  expect(find("[data-speak]").dataset.speak).toBe("listening")
  await click("[data-speak]")
  await act(async () => settle(10))
  expect(find<HTMLInputElement>('[data-decisions-own="rethink"]').value).toBe(
    "It is Monday, not Friday.",
  )
})

it("[DSCR-012|test|rethink-mic] spoken words that land after Rethink was left do not replace the answer picked since", async () => {
  let land = () => {}
  const landed = new Promise<void>((resolve) => {
    land = resolve
  })
  await open({ landed })
  await click("[data-decisions-rethink]")
  await click("[data-speak]")
  await click("[data-speak]")
  const escape = () =>
    act(async () => {
      find('[data-decisions-own="rethink"]').dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
      )
    })
  await escape()
  expect(find("[data-speak]").dataset.speak).toBe("idle")
  await escape()
  await act(async () => settle(10))
  expect(document.querySelector('[data-decisions-own="rethink"]')).toBeNull()
  await click('[data-decisions-choice="No one"]')
  await act(async () => land())
  await act(async () => settle(10))
  expect(document.querySelector('[data-decisions-own="rethink"]')).toBeNull()
  expect(find('[data-decisions-option="No one"]').dataset.picked).toBe("true")
  expect(document.body.textContent).not.toMatch(new RegExp(["ten", "et"].join(""), "i"))
})

it("[PRUL-009|test|ui-basis-and-rule-offer] updates open page to stale-rule Rethink on rule change and offers Make it a rule after a reason", async () => {
  const insights = insightsWithRule()
  await open({ insights })
  await act(async () => settle(10))
  expect(document.querySelector("[data-decisions-rethink-primary]")).toBeNull()
  expect(document.body.textContent).toContain("A guess: no rule covers this")
  expect(document.body.textContent).not.toMatch(new RegExp(["ten", "et"].join(""), "i"))

  await act(async () => {
    await insights.changeRule("desktop", {
      kind: "edit",
      ruleId: "keep-order",
      baseRev: 1,
      text: "Keep strict event order across retries.",
    })
  })
  await act(async () => settle(10))
  const rows = [...document.querySelectorAll("[data-decisions-assumption]")]
  expect(rows[0]?.getAttribute("data-rule-state")).toBe("changed")
  expect(rows[0]?.textContent).toContain("Rule changed since this was asked")
  expect(find("[data-decisions-stale-rule]").textContent).toContain(
    "Rule changed since this was asked",
  )
  expect(find("[data-decisions-rethink-primary]").textContent).toContain("Rethink")
  expect(document.querySelector(".decisions-view-auto-pick")).toBeNull()

  await click('[data-decisions-choice="No one"]')
  expect(document.querySelector("[data-decisions-rethink-primary]")).toBeNull()
  expect(find("[data-decisions-send]").getAttribute("aria-label")).toBe("Send No one")
  expect(document.body.textContent).not.toMatch(new RegExp(["ten", "et"].join(""), "i"))
})

it("[PRUL-009|test|ui-rule-questions-group] places Rule questions in their own queue group after blocking asks and before calm asks", async () => {
  const customSessions = [
    summary("s-urgent", "desktop", 10, "needs-you", {
      ask: {
        askId: "a".repeat(32),
        question: "Blocking ask?",
        choices: [
          { label: "Yes", consequence: "Ship" },
          { label: "No", consequence: "Wait" },
        ],
        recommended: 0,
        reason: "Fastest",
      },
    }),
    summary("s-rule", "desktop", 20, "needs-you", {
      running: true,
      ask: {
        askId: "b".repeat(32),
        kind: "rule",
        question: "Make event ordering a rule?",
        choices: [
          { label: "Make it a rule", consequence: "Agents follow it." },
          { label: "Ask me each time", consequence: "Do not ask again." },
          { label: "Just this once", consequence: "Leave rules unchanged." },
        ],
        recommended: 0,
        reason: "Guessed twice",
      },
    }),
    summary("s-calm", "desktop", 30, "needs-you", {
      running: true,
      ask: {
        askId: "c".repeat(32),
        question: "Non-blocking ask?",
        choices: [
          { label: "Now", consequence: "Now" },
          { label: "Later", consequence: "Later" },
        ],
        recommended: 0,
        reason: "Can wait",
      },
    }),
  ]
  await open({
    customSessions,
    insights: sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) }),
  })
  await act(async () => settle(10))
  const labels = [...document.querySelectorAll(".decisions-view-list-label")].map(
    (each) => each.textContent,
  )
  expect(labels.slice(0, 3)).toEqual(["Waiting on you", "Rule questions", "Not urgent"])
  expect(find("[data-decisions-rule-questions]").textContent).toBe("Rule questions")
  const rows = [
    ...document.querySelectorAll<HTMLButtonElement>("[data-decisions-row]"),
  ].map((each) => each.dataset.decisionsRow)
  expect(rows).toEqual(["a".repeat(32), "b".repeat(32), "c".repeat(32)])
  await click(`[data-decisions-row="${"b".repeat(32)}"]`)
  expect(document.querySelector(".decisions-view-auto-pick")).toBeNull()
  expect(
    document.querySelector('[data-decisions-choice="Ask me each time"]'),
  ).not.toBeNull()
  expect(document.body.textContent).not.toMatch(new RegExp(["ten", "et"].join(""), "i"))
})

it("[PRUL-009|test|ui-overview-rules-live] renders fresh proposals in a single menu with baseRev and stale proposals as dismiss-only", async () => {
  const base = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const changeRule = vi.fn().mockResolvedValue("done")
  const insights: DecisionInsightsSource = {
    ...base,
    read: async (projectId) => {
      const data = await base.read(projectId)
      if (projectId !== "payments") return data
      return {
        ...data,
        proposals: [
          {
            id: "prp-fresh",
            text: "Keep idempotency keys on retries.",
            source: "From your decisions",
            ruleId: "pay-order",
            baseRev: 2,
            stale: false,
          },
          {
            id: "prp-stale",
            text: "Outdated rule update.",
            source: "From earlier decision",
            ruleId: "pay-order",
            baseRev: 1,
            stale: true,
          },
        ],
      }
    },
    changeRule,
  }
  await open({ insights })
  await click('[data-decisions-place="overview"]')
  await click('[data-decisions-project-row="payments"] button')
  await act(async () => settle(10))

  const freshRow = find('[data-decisions-proposal="prp-fresh"]')
  expect(freshRow.hasAttribute("data-proposal-stale")).toBe(false)
  expect(freshRow.querySelectorAll("button")).toHaveLength(1)
  const freshMenu = find('[data-decisions-proposal-menu="prp-fresh"]')
  await act(async () => {
    freshMenu.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }))
    freshMenu.click()
  })
  await click('[data-decisions-proposal-accept="prp-fresh"]')
  expect(changeRule).toHaveBeenCalledWith("payments", {
    kind: "accept",
    proposalId: "prp-fresh",
    text: "Keep idempotency keys on retries.",
    ruleId: "pay-order",
    baseRev: 2,
  })

  const staleRow = find('[data-decisions-proposal="prp-stale"]')
  expect(staleRow.hasAttribute("data-proposal-stale")).toBe(true)
  expect(staleRow.textContent).toContain(
    "Out of date — the rule changed since this was proposed",
  )
  expect(
    staleRow.querySelector('[data-decisions-proposal-accept="prp-stale"]'),
  ).toBeNull()
  expect(staleRow.querySelectorAll("button")).toHaveLength(1)
  await click('[data-decisions-proposal-reject="prp-stale"]')
  expect(changeRule).toHaveBeenLastCalledWith("payments", {
    kind: "reject",
    proposalId: "prp-stale",
  })
  expect(document.body.textContent).not.toMatch(new RegExp(["ten", "et"].join(""), "i"))
})

it("Cmd+Enter opens Rethink instead of sending when a cited rule is stale, and j focuses Rethink primary", async () => {
  const insights = insightsWithRule()
  const source = await open({ insights })
  await act(async () => {
    await insights.changeRule("desktop", {
      kind: "edit",
      ruleId: "keep-order",
      baseRev: 1,
      text: "Newer wording",
    })
  })
  await act(async () => settle(10))
  expect(document.querySelector("[data-decisions-rethink-primary]")).not.toBeNull()

  await act(async () => {
    find("[data-decisions-view]").dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "Enter",
        metaKey: true,
        bubbles: true,
        cancelable: true,
      }),
    )
  })
  await act(async () => settle(10))
  expect(sends(source)).toHaveLength(0)
  const rethinkInput = find<HTMLInputElement>('[data-decisions-own="rethink"]')
  expect(rethinkInput).not.toBeNull()

  await act(async () => {
    rethinkInput.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
    )
  })
  await act(async () => settle(10))
  await act(async () => {
    find("[data-decisions-view]").dispatchEvent(
      new KeyboardEvent("keydown", { key: "j", bubbles: true, cancelable: true }),
    )
  })
  await act(async () => settle(10))
  await act(async () => {
    find("[data-decisions-view]").dispatchEvent(
      new KeyboardEvent("keydown", { key: "k", bubbles: true, cancelable: true }),
    )
  })
  await act(async () => settle(10))
  expect(document.activeElement).toBe(
    document.querySelector("[data-decisions-rethink-primary]"),
  )
})

it("ReasonDock trims >240-byte reasons to a valid UTF-8 rule text before Make it a rule", async () => {
  const insights = insightsWithRule()
  const explain = vi.spyOn(insights, "explain")
  const changeRule = vi.spyOn(insights, "changeRule")
  await open({ insights })
  await click('[data-decisions-choice="No one"]')
  await click("[data-decisions-send]")
  await act(async () => settle(20))
  const longReason =
    "Always verify ledger ordering before emitting payout events. ".repeat(6)
  expect(new TextEncoder().encode(longReason.trim()).length).toBeGreaterThan(240)
  await type("[data-decisions-why]", longReason)
  await click("[data-decisions-why-save]")
  expect(explain).toHaveBeenCalledWith("a", "one", longReason.trim())
  expect(find("[data-decisions-reason-step]").dataset.decisionsReasonStep).toBe("offer")
  await click("[data-decisions-make-rule]")
  expect(changeRule).toHaveBeenCalledTimes(1)
  const sentChange = changeRule.mock.calls[0]?.[1]
  expect(sentChange?.kind).toBe("confirm")
  if (sentChange?.kind === "confirm") {
    expect(new TextEncoder().encode(sentChange.text).length).toBeLessThanOrEqual(240)
    expect(sentChange.text.length).toBeGreaterThan(0)
  }
  expect(find("[data-decisions-reason-saved]").textContent).toContain("Rule added to")
})

it("Overview discloses truncated project rules, keeps authoritative Rules tile total, and does not falsely disable proposals targeting omitted rules", async () => {
  const base = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const changeRule = vi.fn().mockResolvedValue("done")
  const insights: DecisionInsightsSource = {
    ...base,
    read: async (projectId) => {
      const data = await base.read(projectId)
      if (projectId !== "payments") return data
      return {
        ...data,
        totals: { ...data.totals, rules: 64 },
        proposals: [
          {
            id: "prp-omitted-valid",
            text: "Clarify omitted rule wording.",
            source: "From your decisions",
            ruleId: "pay-omitted",
            baseRev: 3,
            stale: false,
          },
          {
            id: "prp-omitted-stale",
            text: "Server-marked stale update.",
            source: "From earlier decision",
            ruleId: "pay-omitted",
            baseRev: 1,
            stale: true,
          },
        ],
      }
    },
    rules: async (projectId) => {
      if (projectId !== "payments") return base.rules(projectId)
      return {
        rules: [
          {
            id: "pay-order",
            rev: 2,
            text: "Keep the order of money events, even when it costs a day.",
            source: "From 4 decisions · confirmed Dec 12",
          },
          {
            id: "pay-cards",
            rev: 1,
            text: "Never store card data, even briefly.",
            source: "From the payments vision doc",
          },
        ],
        truncated: true,
      }
    },
    changeRule,
  }
  await open({ insights })
  await click('[data-decisions-place="overview"]')
  await click('[data-decisions-project-row="payments"] button')
  await act(async () => settle(10))

  expect(find("[data-decisions-rules-truncated]").textContent).toBe(
    "Showing the first 2 rules.",
  )
  expect(find("[data-decisions-tiles]").textContent).toContain("Rules64")

  const validRow = find('[data-decisions-proposal="prp-omitted-valid"]')
  expect(validRow.hasAttribute("data-proposal-stale")).toBe(false)
  const validMenu = find('[data-decisions-proposal-menu="prp-omitted-valid"]')
  await act(async () => {
    validMenu.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }))
    validMenu.click()
  })
  await click('[data-decisions-proposal-accept="prp-omitted-valid"]')
  expect(changeRule).toHaveBeenCalledWith("payments", {
    kind: "accept",
    proposalId: "prp-omitted-valid",
    text: "Clarify omitted rule wording.",
    ruleId: "pay-omitted",
    baseRev: 3,
  })

  const staleRow = find('[data-decisions-proposal="prp-omitted-stale"]')
  expect(staleRow.hasAttribute("data-proposal-stale")).toBe(true)
  expect(staleRow.textContent).toContain(
    "Out of date — the rule changed since this was proposed",
  )
})

it("DecisionDoc and DecisionsSurface do not mark an omitted rule as stale when truncated, while still flagging a present changed rule", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const listeners = new Set<() => void>()
  let rules: readonly ProjectRule[] = [
    { id: "present-rule", rev: 1, text: "Keep logs concise.", source: "" },
  ]
  const insights: DecisionInsightsSource = {
    ...sample,
    subscribe: (listener) => {
      listeners.add(listener)
      const off = sample.subscribe(listener)
      return () => {
        listeners.delete(listener)
        off()
      }
    },
    rules: (projectId) =>
      projectId === "desktop"
        ? Promise.resolve({ rules, truncated: true })
        : sample.rules(projectId),
  }
  const index = testIndex()
  const baseAsk = ask("one", "easy")
  const customAsk = {
    ...baseAsk,
    assumptions: [
      {
        text: "Omitted rule applies",
        basis: "rule" as const,
        rule: { id: "omitted-rule", rev: 1 },
      },
      {
        text: "Present rule applies",
        basis: "rule" as const,
        rule: { id: "present-rule", rev: 1 },
      },
    ],
  }
  const sessions = index.sessions.map((session) =>
    session.id === "a"
      ? summary("a", "desktop", 100, "needs-you", { ask: customAsk })
      : session,
  )
  await open({ insights, customSessions: sessions })
  await act(async () => settle(10))

  const rows = [...document.querySelectorAll<HTMLElement>("[data-decisions-assumption]")]
  expect(rows).toHaveLength(2)
  expect(rows[0]?.dataset.ruleState).toBe("unknown")
  expect(rows[0]?.textContent).toContain("From a desktop rule")
  expect(rows[0]?.textContent).not.toContain("Rule changed since this was asked")
  expect(rows[1]?.dataset.ruleState).toBe("current")
  expect(rows[1]?.textContent).toContain("Keep logs concise.")
  expect(document.querySelector("[data-decisions-rethink-primary]")).toBeNull()

  rules = [{ id: "present-rule", rev: 2, text: "Keep logs terse.", source: "" }]
  await act(async () => {
    listeners.forEach((listener) => listener())
  })
  await act(async () => settle(10))

  const updated = [
    ...document.querySelectorAll<HTMLElement>("[data-decisions-assumption]"),
  ]
  expect(updated[0]?.dataset.ruleState).toBe("unknown")
  expect(updated[1]?.dataset.ruleState).toBe("changed")
  expect(updated[1]?.textContent).toContain("Rule changed since this was asked")
  expect(document.querySelector("[data-decisions-rethink-primary]")).not.toBeNull()
})

it("RulesSection renders fallback copy instead of 0 rules when rules are empty and truncated", async () => {
  const base = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const insights: DecisionInsightsSource = {
    ...base,
    read: async (projectId) => {
      const data = await base.read(projectId)
      if (projectId !== "payments") return data
      return {
        ...data,
        totals: { ...data.totals, rules: 5 },
      }
    },
    rules: async (projectId) =>
      projectId === "payments" ? { rules: [], truncated: true } : base.rules(projectId),
  }
  await open({ insights })
  await click('[data-decisions-place="overview"]')
  await click('[data-decisions-project-row="payments"] button')
  await act(async () => settle(10))

  expect(document.querySelector("[data-decisions-rules-empty]")).toBeNull()
  expect(document.querySelector("[data-decisions-rules]")).toBeNull()
  expect(find("[data-decisions-rules-truncated]").textContent).toBe(
    "Some rules could not be shown.",
  )
  expect(find("[data-decisions-rules-truncated]").textContent).not.toContain(
    "Showing the first 0 rules.",
  )
  expect(find("[data-decisions-tiles]").textContent).toContain("Rules5")
})

it("useProjectRulesRead immediately clears prior rules and truncated flag on workspace switch, source switch, or source removal", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const listenersA = new Set<() => void>()
  let workspaceA = "ws-a"
  let resolveWsB: ((value: ProjectRulesList) => void) | undefined
  const sourceA: DecisionInsightsSource = {
    ...sample,
    workspaceId: () => workspaceA,
    subscribe: (listener) => {
      listenersA.add(listener)
      return () => {
        listenersA.delete(listener)
      }
    },
    rules: () => {
      if (workspaceA === "ws-a") {
        return Promise.resolve({
          rules: [{ id: "r-a", rev: 1, text: "Rule from ws-a.", source: "" }],
          truncated: true,
        })
      }
      return new Promise((resolve) => {
        resolveWsB = resolve
      })
    },
  }

  let resolveSourceB: ((value: ProjectRulesList) => void) | undefined
  const sourceB: DecisionInsightsSource = {
    ...sample,
    workspaceId: () => "ws-c",
    subscribe: () => () => {},
    rules: () =>
      new Promise((resolve) => {
        resolveSourceB = resolve
      }),
  }

  let latest: ReturnType<typeof useProjectRulesRead> | undefined
  function Probe({ projectId }: { projectId: string }) {
    latest = useProjectRulesRead(projectId)
    return null
  }

  const renderWith = async (insights: DecisionInsightsSource | undefined) => {
    await act(async () => {
      root.render(
        <DecisionPortsProvider insights={insights} call={undefined}>
          <Probe projectId="proj-a" />
        </DecisionPortsProvider>,
      )
    })
  }

  await renderWith(sourceA)
  await act(async () => settle(10))
  expect(latest?.rules).toEqual([
    { id: "r-a", rev: 1, text: "Rule from ws-a.", source: "" },
  ])
  expect(latest?.truncated).toBe(true)
  expect(latest?.failed).toBe(false)

  workspaceA = "ws-b"
  await act(async () => {
    listenersA.forEach((listener) => listener())
  })
  expect(latest?.rules).toBeUndefined()
  expect(latest?.truncated).toBe(false)
  expect(latest?.failed).toBe(false)

  await act(async () => {
    resolveWsB?.({
      rules: [{ id: "r-b", rev: 1, text: "Rule from ws-b.", source: "" }],
      truncated: true,
    })
    await settle(10)
  })
  expect(latest?.rules).toEqual([
    { id: "r-b", rev: 1, text: "Rule from ws-b.", source: "" },
  ])
  expect(latest?.truncated).toBe(true)

  await renderWith(sourceB)
  expect(latest?.rules).toBeUndefined()
  expect(latest?.truncated).toBe(false)
  expect(latest?.failed).toBe(false)

  await act(async () => {
    resolveSourceB?.({
      rules: [{ id: "r-c", rev: 1, text: "Rule from sourceB.", source: "" }],
      truncated: true,
    })
    await settle(10)
  })
  expect(latest?.rules).toEqual([
    { id: "r-c", rev: 1, text: "Rule from sourceB.", source: "" },
  ])
  expect(latest?.truncated).toBe(true)

  await renderWith(undefined)
  expect(latest?.rules).toBeUndefined()
  expect(latest?.truncated).toBe(false)
  expect(latest?.failed).toBe(false)
})

it("useProjectRulesRead does not resurrect stale rules, truncated state, or failures after leaving a workspace or detaching a source", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const listeners = new Set<() => void>()
  let workspace = "ws-a"
  const pending: {
    resolve: (value: ProjectRulesList) => void
    reject: (reason?: unknown) => void
  }[] = []
  const source: DecisionInsightsSource = {
    ...sample,
    workspaceId: () => workspace,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    rules: () =>
      new Promise<ProjectRulesList>((resolve, reject) => {
        pending.push({ resolve, reject })
      }),
  }

  let latest: ReturnType<typeof useProjectRulesRead> | undefined
  function Probe({ projectId }: { projectId: string }) {
    latest = useProjectRulesRead(projectId)
    return null
  }

  const renderWith = async (insights: DecisionInsightsSource | undefined) => {
    await act(async () => {
      root.render(
        <DecisionPortsProvider insights={insights} call={undefined}>
          <Probe projectId="proj-a" />
        </DecisionPortsProvider>,
      )
    })
  }

  const notify = async () => {
    await act(async () => {
      listeners.forEach((listener) => listener())
    })
  }

  await renderWith(source)
  expect(pending).toHaveLength(1)
  await act(async () => {
    pending[0]?.resolve({
      rules: [{ id: "old-a", rev: 1, text: "Old ws-a rule.", source: "" }],
      truncated: true,
    })
    await settle(10)
  })
  expect(latest?.rules?.map((each) => each.id)).toEqual(["old-a"])
  expect(latest?.truncated).toBe(true)

  await notify()
  expect(pending).toHaveLength(2)
  expect(latest?.rules?.map((each) => each.id)).toEqual(["old-a"])
  expect(latest?.truncated).toBe(true)

  workspace = "ws-b"
  await notify()
  expect(pending).toHaveLength(3)
  expect(latest?.rules).toBeUndefined()
  expect(latest?.truncated).toBe(false)

  workspace = "ws-a"
  await notify()
  expect(pending).toHaveLength(4)
  expect(latest?.rules).toBeUndefined()
  expect(latest?.truncated).toBe(false)
  expect(latest?.failed).toBe(false)

  await act(async () => {
    pending[3]?.resolve({
      rules: [{ id: "fresh-a", rev: 2, text: "Fresh ws-a rule.", source: "" }],
      truncated: true,
    })
    await settle(10)
  })
  expect(latest?.rules?.map((each) => each.id)).toEqual(["fresh-a"])
  expect(latest?.truncated).toBe(true)

  await renderWith(undefined)
  expect(latest?.rules).toBeUndefined()
  expect(latest?.truncated).toBe(false)

  await renderWith(source)
  expect(pending).toHaveLength(5)
  expect(latest?.rules).toBeUndefined()
  expect(latest?.truncated).toBe(false)
  expect(latest?.failed).toBe(false)

  const errSpy = vi.spyOn(console, "error").mockImplementation(() => {})
  try {
    await act(async () => {
      pending[4]?.reject(new Error("ws-a failed"))
      await settle(10)
    })
    expect(latest?.failed).toBe(true)
    expect(latest?.rules).toBeUndefined()

    workspace = "ws-b"
    await notify()
    expect(pending).toHaveLength(6)
    expect(latest?.failed).toBe(false)

    workspace = "ws-a"
    await notify()
    expect(pending).toHaveLength(7)
    expect(latest?.failed).toBe(false)
    expect(latest?.rules).toBeUndefined()

    await act(async () => {
      pending[6]?.resolve({
        rules: [{ id: "recovered-a", rev: 3, text: "Recovered rule.", source: "" }],
        truncated: false,
      })
      await settle(10)
    })
    expect(latest?.failed).toBe(false)
    expect(latest?.rules?.map((each) => each.id)).toEqual(["recovered-a"])
  } finally {
    errSpy.mockRestore()
  }
})

it("RulesSection transitions from error to Reading the rules while retry is in flight and renders rules when retry resolves", async () => {
  const base = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  let shouldFail = true
  let retryCalls = 0
  let resolveRetry: ((value: ProjectRulesList) => void) | undefined
  const insights: DecisionInsightsSource = {
    ...base,
    rules: (projectId) => {
      if (projectId !== "payments") return base.rules(projectId)
      if (shouldFail) return Promise.reject(new Error("rules offline"))
      retryCalls += 1
      return new Promise<ProjectRulesList>((resolve) => {
        resolveRetry = resolve
      })
    },
  }
  const errSpy = vi.spyOn(console, "error").mockImplementation(() => {})
  try {
    await open({ insights })
    await click('[data-decisions-place="overview"]')
    await click('[data-decisions-project-row="payments"] button')
    await act(async () => settle(10))

    const rulesSection = find('section[aria-labelledby="decisions-rules"]')
    expect(rulesSection.textContent).toContain("Could not read the rules.")
    const tryAgain = [...rulesSection.querySelectorAll("button")].find(
      (button) => button.textContent?.trim() === "Try again",
    )
    if (!tryAgain) throw new Error("missing Try again button")

    shouldFail = false
    await act(async () => {
      tryAgain.click()
    })
    expect(retryCalls).toBe(1)
    expect(rulesSection.textContent).toContain("Reading the rules…")
    expect(rulesSection.textContent).not.toContain("Could not read the rules.")

    await act(async () => {
      resolveRetry?.({
        rules: [
          {
            id: "pay-order",
            rev: 1,
            text: "Keep the order of money events.",
            source: "Confirmed",
          },
        ],
        truncated: false,
      })
      await settle(10)
    })
    expect(rulesSection.textContent).toContain("Keep the order of money events.")
    expect(rulesSection.textContent).not.toContain("Reading the rules…")
  } finally {
    errSpy.mockRestore()
  }
})

it("useInsights clears prior insights when the source detaches or changes identity on the same workspace", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const dataA = await sample.read(null)
  let resolveSecondA: ((value: typeof dataA) => void) | undefined
  let callsA = 0
  const sourceA: DecisionInsightsSource = {
    ...sample,
    workspaceId: () => "ws-same",
    subscribe: () => () => {},
    read: () => {
      callsA += 1
      if (callsA === 1) return Promise.resolve(dataA)
      return new Promise((resolve) => {
        resolveSecondA = resolve
      })
    },
  }
  let resolveB: ((value: typeof dataA) => void) | undefined
  const sourceB: DecisionInsightsSource = {
    ...sample,
    workspaceId: () => "ws-same",
    subscribe: () => () => {},
    read: () =>
      new Promise((resolve) => {
        resolveB = resolve
      }),
  }

  let latest: ReturnType<typeof useInsights> | undefined
  function Probe() {
    latest = useInsights(null)
    return null
  }
  const renderWith = async (insights: DecisionInsightsSource | undefined) => {
    await act(async () => {
      root.render(
        <DecisionPortsProvider insights={insights} call={undefined}>
          <Probe />
        </DecisionPortsProvider>,
      )
    })
  }

  await renderWith(sourceA)
  await act(async () => settle(10))
  expect(latest?.read.state).toBe("read")
  expect(latest?.read.insights).toBe(dataA)

  await renderWith(sourceB)
  expect(latest?.read.state).toBe("reading")
  expect(latest?.read.insights).toBeUndefined()

  await act(async () => {
    resolveB?.(dataA)
    await settle(10)
  })
  expect(latest?.read.state).toBe("read")

  await renderWith(undefined)
  expect(latest?.read.state).toBe("reading")
  expect(latest?.read.insights).toBeUndefined()

  await renderWith(sourceA)
  expect(callsA).toBe(2)
  expect(latest?.read.state).toBe("reading")
  expect(latest?.read.insights).toBeUndefined()

  await act(async () => {
    resolveSecondA?.(dataA)
    await settle(10)
  })
  expect(latest?.read.state).toBe("read")
})

function controlled(
  overrides: Partial<DecisionInsightsSource> = {},
  queue: Partial<HelperQueue> = {},
) {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const listeners = new Set<() => void>()
  let shown: HelperQueue = { ...emptyHelperQueue, ...queue }
  const source: DecisionInsightsSource = {
    ...sample,
    queue: () => shown,
    ...overrides,
    subscribe: (listener) => {
      listeners.add(listener)
      const off = sample.subscribe(listener)
      return () => {
        listeners.delete(listener)
        off()
      }
    },
  }
  return {
    source,
    tell: async (next: Partial<HelperQueue> = {}) => {
      shown = { ...shown, ...next }
      await act(async () => listeners.forEach((listener) => listener()))
      await act(async () => settle(10))
    },
  }
}

const returnedAsk = (askId: string) => ({
  sessionId: "a",
  askId,
  question: `Returned ${askId}?`,
  why: "A rule covers it.",
  atMs: 1,
})

const status = (selector: string) =>
  document.querySelector(`${selector} [role="status"]`)?.textContent

it("[DHLP-010|test|show-anyway-says-why] says why a returned question was not shown, offers another try only when one can work, and names the question", async () => {
  let answer: ShownAnyway = { answer: "unavailable" }
  const showAnyway = vi.fn(() => Promise.resolve(answer))
  const { source } = controlled({ showAnyway }, { returned: [returnedAsk("r1")] })
  await open({ insights: source })
  const button = () => find<HTMLButtonElement>('[data-decisions-helper-show="r1"]')
  expect(button().getAttribute("aria-label")).toBe("Show me anyway: Returned r1?")
  await click('[data-decisions-helper-show="r1"]')
  expect(status("[data-decisions-helper-returned]")).toBe(
    "Could not reach the gateway. Try again.",
  )
  expect(button().textContent).toBe("Try again")
  expect(button().getAttribute("aria-label")).toBe("Try again: Returned r1?")
  answer = { answer: "another-open" }
  await click('[data-decisions-helper-show="r1"]')
  expect(status("[data-decisions-helper-returned]")).toContain(
    "Another question is open in that chat",
  )
  expect(button().disabled).toBe(false)
  answer = { answer: "not-returned" }
  await click('[data-decisions-helper-show="r1"]')
  expect(status("[data-decisions-helper-returned]")).toBe("This was already shown again.")
  expect(button().disabled).toBe(true)
  expect(showAnyway).toHaveBeenCalledTimes(3)
})

it("[DHLP-010|test|show-anyway-back] says the question is back once it waits, and moves focus to the next row that was sent back", async () => {
  const { source, tell } = controlled(
    { showAnyway: () => Promise.resolve({ answer: "shown", askId: "one" }) },
    { returned: [returnedAsk("r1"), returnedAsk("r2")] },
  )
  await open({ insights: source })
  find('[data-decisions-helper-show="r1"]').focus()
  await click('[data-decisions-helper-show="r1"]')
  await tell({ returned: [returnedAsk("r2")] })
  expect(find("[data-decisions-helper-back]").textContent).toBe(
    "It is back in Decisions.",
  )
  expect(document.activeElement).toBe(find('[data-decisions-helper-show="r2"]'))
  await tell({ returned: [] })
  expect(document.activeElement).toBe(find("[data-decisions-row]"))
})

it("[DHLP-010|test|queue-failed-and-truncated] says the helper's list is cut short, and that it could not be read, with a retry", async () => {
  const readQueueAgain = vi.fn()
  const { source, tell } = controlled(
    { readQueueAgain },
    { returned: [returnedAsk("r1"), returnedAsk("r2")], truncated: true },
  )
  await open({ insights: source })
  expect(find("[data-decisions-helper-truncated]").textContent).toBe(
    "Showing the latest 2.",
  )
  expect(document.querySelector("[data-decisions-helper-failed]")).toBeNull()
  await tell({ returned: [], failed: true })
  expect(find("[data-decisions-helper-failed]").textContent).toContain("Could not read")
  await click("[data-decisions-helper-failed] button")
  expect(readQueueAgain).toHaveBeenCalledTimes(1)
})

it("[DHLP-010|test|recent-show-anyway] offers Show me anyway in the log only for a question that can still be shown", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const row = {
    by: "sent-back",
    against: false,
    sessionId: "a",
    answer: "Rule.",
  } as const
  let first = true
  const { source, tell } = controlled({
    read: async (projectId) => ({
      ...(await sample.read(projectId)),
      recent: [
        {
          ...row,
          askId: "can",
          question: "Can?",
          ...(first ? { canShowAnyway: true as const } : {}),
        },
        { ...row, askId: "cannot", question: "Cannot?" },
      ],
    }),
    showAnyway: () => Promise.resolve({ answer: "shown", askId: "again" }),
  })
  await open({ insights: source })
  await click('[data-decisions-place="overview"]')
  await click('[data-decisions-project-row="payments"] button')
  const button = find('[data-decisions-recent-show-anyway="can"]')
  expect(button.getAttribute("aria-label")).toBe("Show me anyway: Can?")
  expect(find('[data-decisions-recent-row="can"]').textContent).toContain(
    "Sent back by the helper",
  )
  expect(
    document.querySelector('[data-decisions-recent-show-anyway="cannot"]'),
  ).toBeNull()
  button.focus()
  await click('[data-decisions-recent-show-anyway="can"]')
  first = false
  await tell()
  expect(document.querySelector("[data-decisions-recent-show-anyway]")).toBeNull()
  expect(document.activeElement?.textContent).toBe("It is back in Decisions.")
})

it("[DHLP-009|test|helper-rev-from-save] a second toggle right after the first saves against the revision the first returned", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const stale = await sample.read(null)
  const setHelper = vi.fn(sample.setHelper)
  const { source } = controlled({ read: () => Promise.resolve(stale), setHelper })
  await open({ insights: source })
  await click('[data-decisions-place="overview"]')
  await openHelper()
  expect(find("[data-decisions-helper-suggests]").textContent).toBe(
    "The helper could answer these for you.",
  )
  await click('[data-decisions-helper-line="learning"]')
  await click('[data-decisions-helper-setting="askWhy"]')
  const askWhy = find('[data-decisions-helper-setting="askWhy"]')
  expect(askWhy.getAttribute("aria-checked")).toBe("false")
  await click('[data-decisions-helper-setting="screen"]')
  expect(setHelper.mock.calls.map(([, , rev]) => rev)).toEqual([
    stale.helper.rev,
    stale.helper.rev + 1,
  ])
  expect(document.querySelector("[data-decisions-helper-failure]")).toBeNull()
})

it("[DHLP-009|test|helper-save-says-why] says why a helper setting was not saved, aloud", async () => {
  let failure: "stale" | "refused" | "unavailable" = "stale"
  const { source } = controlled({
    setHelper: () => Promise.resolve({ status: failure }),
  })
  await open({ insights: source })
  await click('[data-decisions-place="overview"]')
  await openHelper("learning")
  const said = async () => {
    await click('[data-decisions-helper-setting="askWhy"]')
    const note = find("[data-decisions-helper-failure]")
    expect(note.getAttribute("role")).toBe("status")
    return note.textContent
  }
  expect(await said()).toContain("changed elsewhere")
  failure = "refused"
  expect(await said()).toContain("not allowed")
  failure = "unavailable"
  expect(await said()).toContain("Could not reach the gateway")
})

it("[DHLP-009|test|notes-say-where-from] notes name their project and rule, say when more exist, and deleting one keeps focus in the list", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  let notes: readonly HelperNote[] = [
    { id: "n1", text: "Prefers order.", source: "6 decisions", projectId: "payments" },
    { id: "n2", text: "Small steps.", source: "A rule", ruleId: "r", ruleRev: 1 },
  ]
  let answer: "done" | "gone" = "done"
  const { source, tell } = controlled({
    read: async (projectId) => ({
      ...(await sample.read(projectId)),
      notes,
      notesTruncated: true,
    }),
    forgetNote: (noteId) => {
      notes = notes.filter((each) => each.id !== noteId)
      return Promise.resolve(answer)
    },
  })
  await open({ insights: source })
  await click('[data-decisions-place="overview"]')
  await openHelper("notes")
  const items = [...document.querySelectorAll("[data-decisions-notes] li")]
  expect(items[0]?.textContent).toContain("payments · 6 decisions")
  expect(items[0]?.querySelector("[data-decisions-note-rule]")).toBeNull()
  expect(items[1]?.textContent).toContain("Points to a rule")
  expect(find("[data-decisions-notes-truncated]").textContent).toBe(
    "Showing the latest 2 notes.",
  )
  find('[data-decisions-note-delete="n1"]').focus()
  await click('[data-decisions-note-delete="n1"]')
  await tell()
  expect(document.activeElement).toBe(find('[data-decisions-note-delete="n2"]'))
  answer = "gone"
  await click('[data-decisions-note-delete="n2"]')
  expect(document.body.textContent).toContain("That note was already gone.")
  await tell()
  expect(document.activeElement).toBe(find(".decisions-helper-notes"))
})

it("[DHLP-009|test|helper-model-selectable] offers only models an agent can run, and keeps Reset with no models listed", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const setHelper = vi.fn(sample.setHelper)
  const read = async (projectId: string | null) => {
    const insights = await sample.read(projectId)
    return {
      ...insights,
      helper: {
        ...insights.helper,
        defaults: { ...insights.helper.defaults, agent: "claude", model: "old-model" },
      },
    }
  }
  const { source } = controlled({ read, setHelper })
  const claude = fixtureCatalog.agents.find((each) => each.agent === "claude")
  const model = claude?.models[0]
  if (!claude || !model) throw new Error("no Claude model in the fixture")
  await open({
    insights: source,
    catalog: {
      ...fixtureCatalog,
      agents: [
        { ...claude, models: [model] },
        {
          agent: "nobody",
          models: [{ ...model, modelId: "orphan", displayName: "Orphan model" }],
        },
      ],
    },
  })
  await click('[data-decisions-place="overview"]')
  await openHelper("model")
  await click("[data-decisions-helper-model] button")
  const offered = [
    ...document.querySelectorAll('[data-slot="model-level-picker-row-label"]'),
  ].map((row) => row.textContent)
  expect(offered).toHaveLength(1)
  expect(offered[0]).not.toContain("Orphan")
  await act(async () => root.unmount())
  root = createRoot(host)
  resetOverviewProject()

  await open({ insights: source })
  await click('[data-decisions-place="overview"]')
  await openHelper("model")
  await click("[data-decisions-helper-model-reset]")
  expect(setHelper).toHaveBeenLastCalledWith(
    null,
    { kind: "clearModel" },
    expect.any(Number),
  )
})

it("[DHLP-009|test|helper-model-named] names the helper's model as its picker does, and falls back to the id of one not listed", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const claude = fixtureCatalog.agents.find((each) => each.agent === "claude")
  const listed = claude?.models[0]
  if (!listed) throw new Error("no Claude model in the fixture")
  const withModel = (model: string) =>
    controlled({
      read: async (projectId) => {
        const insights = await sample.read(projectId)
        return {
          ...insights,
          helper: {
            ...insights.helper,
            defaults: { ...insights.helper.defaults, agent: "claude", model },
          },
        }
      },
    }).source
  const words = () => find("[data-decisions-helper]").textContent
  const pickProject = async () => {
    await click("[data-decisions-back]")
    await click('[data-decisions-project-row="payments"] button')
    await openHelper()
  }

  await open({ insights: withModel(listed.modelId), catalog: fixtureCatalog })
  await click('[data-decisions-place="overview"]')
  await openHelper()
  const short = listed.displayName.replace("Claude ", "")
  expect(words()).toContain(`Model${short}`)
  expect(words()).not.toContain(listed.modelId)
  await pickProject()
  expect(words()).toContain(`Model${short}`)
  await act(async () => root.unmount())
  root = createRoot(host)
  resetOverviewProject()

  await open({ insights: withModel("old-model"), catalog: fixtureCatalog })
  await click('[data-decisions-place="overview"]')
  await openHelper()
  expect(words()).toContain("Modelold-model")
  await pickProject()
  expect(words()).toContain("Modelold-model")
})

it("[PRUL-009|test|add-rule] a person adds a rule to the project they choose, sees it listed, and hears why one was not added", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  let refuse = false
  const changeRule = vi.fn<DecisionInsightsSource["changeRule"]>((projectId, change) =>
    refuse ? Promise.resolve("refused") : sample.changeRule(projectId, change),
  )
  await open({ insights: { ...sample, changeRule } })
  await click('[data-decisions-place="overview"]')
  await openHelper("rules")
  await type("[data-decisions-rule-text]", "  Never ship on Fridays.  ")
  await pick("payments")
  expect(document.querySelectorAll("[data-decisions-rules] li")).toHaveLength(2)
  await click("[data-decisions-rule-add]")
  expect(changeRule).toHaveBeenCalledWith("payments", {
    kind: "confirm",
    text: "Never ship on Fridays.",
  })
  expect(find<HTMLInputElement>("[data-decisions-rule-text]").value).toBe("")
  expect(find("[data-decisions-rules]").textContent).toContain("Never ship on Fridays.")

  refuse = true
  await type("[data-decisions-rule-text]", "Another.")
  await click("[data-decisions-rule-add]")
  expect(find("[data-decisions-rule-failure]").textContent).toContain("did not save")
  expect(find<HTMLInputElement>("[data-decisions-rule-text]").value).toBe("Another.")

  await pick("release")
  expect(document.querySelector("[data-decisions-rule-failure]")).toBeNull()
  expect(find<HTMLInputElement>("[data-decisions-rule-text]").value).toBe("Another.")
  await act(async () => {
    find("[data-decisions-rule-text]").dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
    )
  })
  expect(find<HTMLInputElement>("[data-decisions-rule-text]").value).toBe("")
  expect(document.querySelector("[data-decisions-view]")).not.toBeNull()

  refuse = false
  await pick("payments")
  const menu = document.querySelectorAll<HTMLElement>("[data-decisions-rule-menu]")[0]
  const retired = menu?.dataset.decisionsRuleMenu
  await act(async () => {
    menu?.focus()
    menu?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  await click(`[data-decisions-rule-retire="${retired}"]`)
  await act(async () => settle(10))
  expect(changeRule).toHaveBeenLastCalledWith("payments", {
    kind: "retire",
    ruleId: retired,
    baseRev: 1,
  })
  expect(find("[data-decisions-rules]").textContent).not.toContain("Fridays")
  expect(document.activeElement).toBe(find("[data-decisions-rule-menu]"))
})

it("[PRUL-011|test|rule-for-all-projects-ui] a new rule is for all projects unless one is chosen, and is marked and changed as one inside a project", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  const changeRule = vi.fn<DecisionInsightsSource["changeRule"]>(sample.changeRule)
  await open({ insights: { ...sample, changeRule } })
  await click('[data-decisions-place="overview"]')
  await openHelper("rules")
  const line = () => find('[data-decisions-helper-line="rules"]').textContent
  const before = Number(/(\d+) rules/.exec(line() ?? "")?.[1])
  expect(find("[data-decisions-rule-project]").textContent).toContain("All projects")
  expect(document.querySelector("[data-decisions-rules-empty]")).not.toBeNull()
  await type("[data-decisions-rule-text]", "Never ship on Fridays.")
  await click("[data-decisions-rule-add]")
  expect(changeRule).toHaveBeenCalledWith(null, {
    kind: "confirm",
    text: "Never ship on Fridays.",
  })
  expect(find("[data-decisions-rules]").textContent).toBe(
    "Never ship on Fridays.Your rule",
  )
  expect(line()).toContain(`${before + 1} rules`)
  expect(document.querySelector("[data-decisions-rule-everywhere]")).toBeNull()

  await pick("payments")
  const marked = document.querySelectorAll("[data-decisions-rule-everywhere]")
  expect(marked).toHaveLength(1)
  const row = marked[0]?.closest<HTMLElement>("[data-decisions-rule]")
  expect(row?.textContent).toContain("Never ship on Fridays.")
  const id = row?.dataset.decisionsRule
  await act(async () => {
    find(`[data-decisions-rule-menu="${id}"]`).dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  await click(`[data-decisions-rule-retire="${id}"]`)
  await act(async () => settle(10))
  expect(changeRule).toHaveBeenLastCalledWith("all", {
    kind: "retire",
    ruleId: id,
    baseRev: 1,
  })
  expect(document.querySelector("[data-decisions-rule-everywhere]")).toBeNull()
  await pick("all")
  expect(document.querySelector("[data-decisions-rules-empty]")).not.toBeNull()
})

it("[PRUL-009|test|add-rule] a project that goes away is no longer where a new rule would be added", async () => {
  const sample = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })
  let gone = false
  const { source, tell } = controlled({
    read: async (projectId) => {
      const all = await sample.read(projectId)
      return {
        ...all,
        projects: all.projects.filter((each) => !gone || each.projectId !== "payments"),
      }
    },
  })
  await open({ insights: source })
  await click('[data-decisions-place="overview"]')
  await openHelper("rules")
  await type("[data-decisions-rule-text]", "Small steps.")
  await pick("payments")
  expect(find<HTMLButtonElement>("[data-decisions-rule-add]").disabled).toBe(false)
  gone = true
  await tell()
  expect(find("[data-decisions-rule-project]").textContent).toContain("Choose project")
  expect(find<HTMLButtonElement>("[data-decisions-rule-add]").disabled).toBe(true)
})

const asksForFolder: OwnerAsk = {
  ...ask("one", "easy"),
  choices: [
    {
      label: "Choose a folder",
      consequence: "I start from it.",
      undo: "easy",
      picks: "folder",
    },
    { label: "Start from nothing", consequence: "I write it here.", undo: "easy" },
  ],
}
const openAsking = (more: Parameters<typeof open>[0] = {}) =>
  open({
    ...more,
    customSessions: testIndex().sessions.map((session) =>
      session.id === "a"
        ? summary("a", "desktop", 100, "needs-you", { ask: asksForFolder })
        : session.id === "b"
          ? summary("b", "desktop", 200, "needs-you", { ask: ask("two", "easy") })
          : session.id === "c"
            ? summary("c", "desktop", 300, "needs-you", { ask: ask("three", "easy") })
            : session,
    ),
  })
const folderWindow = () => document.querySelector<HTMLElement>("[data-folder-window]")
const inWindow = async (selector: string, text: string) => {
  const found = [...(folderWindow()?.querySelectorAll<HTMLElement>(selector) ?? [])].find(
    (each) => each.textContent === text,
  )
  if (!found) throw new Error(`the folder window has no ${text}`)
  await act(async () => {
    found.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, button: 0 }))
    found.click()
  })
  await act(async () => settle(10))
}
const sentText = (source: ReturnType<typeof fakeSource>) =>
  sends(source).map(([, message]) => (message as { text: string }).text)

it("[REVIEW-010|test|folder-goes-with-the-answer] picking the choice opens the folder window, and the folder goes with the answer once the person sends it", async () => {
  const source = await openAsking({ folders: sampleMachineFolders() })
  await click('[data-decisions-choice="Choose a folder"]')
  await vi.waitFor(() => expect(folderWindow()?.textContent).toContain("Question one?"))
  await act(async () => settle(10))
  await inWindow('[role="option"]', "code")
  await inWindow("button", "Choose")
  expect(folderWindow()).toBeNull()
  expect(find<HTMLInputElement>('[data-decisions-own="note"]').value).toMatch(
    /^\/Users\/saurav\/code on my computer$/,
  )
  expect(sends(source)).toEqual([])
  await click("[data-decisions-send]")
  expect(sentText(source)[0]).toBe("Choose a folder. /Users/saurav/code on my computer")
})

it("[REVIEW-010|test|folder-goes-with-the-answer] leaving the folder window picks nothing and keeps Decisions open", async () => {
  const source = await openAsking({ folders: sampleMachineFolders() })
  await click('[data-decisions-choice="Choose a folder"]')
  await vi.waitFor(() => expect(folderWindow()).not.toBeNull())
  await act(async () => settle(10))
  await inWindow("button", "Cancel")
  expect(folderWindow()).toBeNull()
  expect(document.querySelector("[data-decisions-view]")).not.toBeNull()
  expect(document.querySelector('[data-decisions-own="note"]')).toBeNull()
  expect(sends(source)).toEqual([])
})

it("[REVIEW-010|test|path-typed-without-a-window] takes the path as words where no folder window can open, and sends nothing without one", async () => {
  const source = await openAsking()
  await click('[data-decisions-choice="Choose a folder"]')
  expect(folderWindow()).toBeNull()
  expect(find<HTMLInputElement>('[data-decisions-own="note"]').placeholder).toBe(
    "The folder's path",
  )
  expect(find<HTMLButtonElement>("[data-decisions-send]").disabled).toBe(true)
  await type('[data-decisions-own="note"]', "~/code/train")
  await click("[data-decisions-send]")
  expect(sentText(source)).toEqual(["Choose a folder. ~/code/train"])
})

it("[REVIEW-010|test|only-the-person-sends-it] Accept all leaves out a question whose suggestion picks a folder", async () => {
  await openAsking({ folders: sampleMachineFolders() })
  await click("[data-decisions-accept-all]")
  const rows = [...document.querySelectorAll("[data-decisions-accept-row]")].map((row) =>
    row.getAttribute("data-decisions-accept-row"),
  )
  expect(rows).toEqual(["b", "c"])
})

it("[REVIEW-010|test|folder-goes-with-the-answer] leaves the person in the path's field when the folder window was opened with a key", async () => {
  await openAsking({ folders: sampleMachineFolders() })
  await act(async () => find("[data-decisions-view]").focus())
  await press("a")
  await vi.waitFor(() => expect(folderWindow()).not.toBeNull())
  await act(async () => settle(10))
  await inWindow('[role="option"]', "code")
  await inWindow("button", "Choose")
  await act(() => new Promise((rest) => setTimeout(rest, 20)))
  expect(document.activeElement).toBe(find('[data-decisions-own="note"]'))
})

it("[REVIEW-010|test|folder-goes-with-the-answer] closes the folder window when its question is no longer asked", async () => {
  const source = await openAsking({ folders: sampleMachineFolders() })
  await click('[data-decisions-choice="Choose a folder"]')
  await vi.waitFor(() => expect(folderWindow()).not.toBeNull())
  await act(async () => {
    source.emit({
      kind: "session",
      session: {
        ...summary("a", "desktop", 400, "needs-you", { ask: ask("later", "easy") }),
        revision: 9,
      },
    })
    await settle(10)
  })
  expect(folderWindow()).toBeNull()
  expect(sends(source)).toEqual([])
})
