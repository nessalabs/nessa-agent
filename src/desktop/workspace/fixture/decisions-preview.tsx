import { useEffect, useState, type ReactNode } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import type { AgentsListDetailsResult } from "@nessa/client/internal"
import described from "../../../../protocol/defaults/agents-described.json"
import { learnAgents } from "../../../onboarding/model/onboarding"
import { ClockProvider } from "../../../clock"
import { makeDesktopStore } from "../../store"
import { createQuestionFlights } from "../application/question-flights"
import { inMemorySource } from "../adapters/in-memory/in-memory-source"
import { fixtureCatalog } from "../adapters/in-memory/fixture-catalog"
import { sampleWorkspace } from "../adapters/in-memory/sample-workspace"
import {
  sampleDecisionInsights,
  sampleRuleQuestionAskId,
} from "../adapters/in-memory/sample-decision-insights"
import { sampleDecisions } from "../adapters/in-memory/sample-decisions"
import type { DecisionSource } from "../application/ports"
import {
  sampleDecisionsCall,
  type CallScriptStep,
} from "../adapters/in-memory/sample-decisions-call"
import { LOCAL_GATEWAY_ID } from "../model/gateway-id"
import { defaultFilter } from "../model/overview/filter"
import { followWorkspace, loadWorkspace } from "../adapters/store/commands"
import { workspaceActions } from "../adapters/store/slice"
import type { OwnerAsk as Ask } from "../model/workspace-index"
import { DecisionsProvider } from "../ui/chrome/decisions-source"
import { DecisionAnswersProvider } from "../ui/decisions/decision-answers"
import { DictationProvider } from "../../dictation"
import { sampleDictation } from "../../../dictation/fixture/sample-dictation"
import { DecisionPortsProvider } from "../ui/decisions/decision-ports"
import { DecisionsHost } from "../ui/decisions/decisions-opening"
import { MachineFoldersContext } from "../../folder-picker/ui/machine-folders-context"
import { sampleMachineFolders } from "../../folder-picker/adapters/in-memory/sample-machine-folders"

learnAgents(described as AgentsListDetailsResult)

const params = new URLSearchParams(location.search)
const state = params.get("state") ?? "queue"
document.documentElement.classList.toggle("dark", params.get("theme") !== "light")

const webhooks: Ask = {
  askId: "a".repeat(32),
  question: "Retry failed Stripe webhooks in place, or through a queue?",
  summary:
    "Refund and charge events fail about 40 times a day when the database is busy.",
  choices: [
    {
      label: "Retry in place",
      consequence: "The handler tries three times, then gives up and logs it.",
      undo: "easy",
      effort: "small",
      pros: ["One file changes"],
      cons: ["Events can still be lost when the database is down for long"],
    },
    {
      label: "Add a retry queue",
      consequence: "Failed events wait in a durable queue and replay in order.",
      undo: "costly",
      effort: "medium",
      pros: ["Nothing is lost", "Replays keep the order"],
      cons: ["A new table and a worker to run"],
    },
    {
      label: "Let Stripe retry",
      consequence: "Answer 500 and let Stripe resend for up to three days.",
      undo: "easy",
      effort: "small",
      cons: ["Stripe resends out of order"],
    },
  ],
  recommended: 1,
  reason: "Three of last week's failures were a refund arriving before its charge.",
  background:
    "The webhook handler in `billing/webhook.rs` writes each event in one transaction. When the database is busy the write times out and the event is dropped.\n\nLast week 41 events were dropped. Three of them were refunds whose charge had not been written yet.\n\nStripe resends a failed event for up to three days, but it does not promise any order, so a refund can land before the charge it undoes.",
  assumptions: [
    {
      text: "Money events must apply in the order they happened.",
      basis: "rule",
      rule: { id: "pay-order", rev: 2 },
    },
    { text: "A refund can wait a few minutes.", basis: "guess" },
    { text: "Stripe resends for up to three days.", basis: "fact" },
  ],
  steps: [
    "Read billing/webhook.rs and its tests",
    "Counted dropped events in last week's logs",
    "Checked how Stripe orders its retries",
  ],
  stakes: "high",
  whyYou: "Money events can arrive out of order while the database is busy.",
}

const invoices: Ask = {
  askId: "b".repeat(32),
  question: "Keep the old invoice PDF layout for existing customers?",
  choices: [
    { label: "Keep it", consequence: "Old customers see the old layout.", undo: "easy" },
    {
      label: "Move everyone",
      consequence: "Everyone gets the new layout now.",
      undo: "easy",
    },
  ],
  recommended: 1,
  reason: "One layout is less to test.",
}

const place: Ask = {
  askId: "d".repeat(32),
  question: "Where is the code that trains the model?",
  choices: [
    {
      label: "Choose a folder",
      consequence: "I read the training script there and start from it.",
      undo: "easy",
      picks: "folder",
    },
    {
      label: "Start from nothing",
      consequence: "I write a small training script in this project.",
      undo: "easy",
    },
  ],
  recommended: 0,
  reason: "Your own script already loads the data the way you want.",
}
const asksForFolder = state.startsWith("folder")

const ruleQuestion: Ask = {
  askId: sampleRuleQuestionAskId,
  kind: "rule",
  question: "When a fix is fast but messy, should agents in #gateway take it?",
  choices: [
    { label: "Make it a rule", consequence: "Agents follow it without asking." },
    { label: "Ask me each time", consequence: "Decline and do not ask about it again." },
    { label: "Just this once", consequence: "Leave rules unchanged for now." },
  ],
  recommended: 0,
  reason: "You picked the proper fix twice this week.",
}

const scripts: Readonly<Record<string, readonly CallScriptStep[]>> = {
  filled: [
    {
      afterMs: 60,
      heard: "Let's do the queue, but keep it small.",
      act: { kind: "fill", askId: webhooks.askId, choice: 1, note: "keep it small" },
    },
  ],
  held: [
    { afterMs: 60, act: { kind: "open", askId: invoices.askId } },
    {
      afterMs: 120,
      heard: "Move everyone.",
      act: { kind: "fill", askId: invoices.askId, choice: 1 },
    },
    { afterMs: 180, heard: "Send it.", act: { kind: "send", askId: invoices.askId } },
  ],
  transcript: [
    {
      afterMs: 60,
      heard: "What does the queue cost us?",
    },
    {
      afterMs: 120,
      heard: "OK, the queue then.",
      act: { kind: "fill", askId: webhooks.askId, choice: 1 },
    },
  ],
}

const call = sampleDecisionsCall({
  elapsed: () => 1_000,
  after: (ms, run) => {
    const timer = window.setTimeout(run, ms)
    return () => window.clearTimeout(timer)
  },
  script: scripts[state.replace("-narrow", "")] ?? [],
})
const insights = sampleDecisionInsights({ now: () => Date.UTC(2026, 11, 19) })

type Store = ReturnType<typeof makeDesktopStore>

function makeStore(): { readonly store: Store; readonly decisions: DecisionSource } {
  const now = 1_000
  const seed = sampleWorkspace(now)
  const [first, second, third] = seed.index.sessions
  const sessions = seed.index.sessions.map((session) =>
    session.id === first?.id
      ? {
          ...session,
          channelId: "payments",
          status: "needs-you" as const,
          ask: asksForFolder ? place : webhooks,
          title: asksForFolder ? "Faster training" : "Billing webhooks",
          updatedAt: now - 300_000,
        }
      : session.id === second?.id
        ? {
            ...session,
            channelId: "payments",
            status: "needs-you" as const,
            ask: invoices,
            title: "Invoice PDFs",
            updatedAt: now - 60_000,
          }
        : session.id === third?.id
          ? {
              ...session,
              channelId: "gateway",
              status: "needs-you" as const,
              running: true as const,
              ask: ruleQuestion,
              title: "Socket reader",
              updatedAt: now - 30_000,
            }
          : { ...session, ask: undefined, questions: undefined },
  )
  const [anyChannel] = seed.index.channels
  const channels = anyChannel
    ? [...seed.index.channels, { ...anyChannel, id: "payments", name: "payments" }]
    : seed.index.channels
  const source = inMemorySource(
    {
      now: () => now,
      after: (ms, run) => {
        const timer = window.setTimeout(run, ms)
        return () => window.clearTimeout(timer)
      },
    },
    { ...seed, index: { ...seed.index, sessions, channels } },
  )
  let next = 0
  const store = makeDesktopStore({
    workspace: source,
    now: () => now,
    newId: () => `id-${++next}`,
    measure: () => ({ width: 1100, height: 800, spare: 256 }),
    overviewFilter: { read: () => defaultFilter, write: () => {} },
    questionFlights: createQuestionFlights(),
    chatActs: { failed: () => {}, asked: () => {} },
  })
  store.dispatch(
    workspaceActions.catalogListed({
      gatewayId: LOCAL_GATEWAY_ID,
      catalog: fixtureCatalog,
    }),
  )
  return {
    store,
    decisions: sampleDecisions({ now: () => now, live: source.ownerDecisions }),
  }
}

const firstId = () => sampleWorkspace(1_000).index.sessions[0]?.id ?? ""

const pause = (ms: number) => new Promise((resolve) => window.setTimeout(resolve, ms))

async function found<T extends Element>(selector: string): Promise<T> {
  for (let tries = 0; tries < 200; tries += 1) {
    const element = document.querySelector<T>(selector)
    if (element) return element
    await pause(25)
  }
  throw new Error(`Preview could not find ${selector}`)
}

async function click(selector: string) {
  ;(await found<HTMLElement>(selector)).click()
  await pause(60)
}

async function type(selector: string, text: string) {
  const field = await found<HTMLInputElement>(selector)
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  setter?.call(field, text)
  field.dispatchEvent(new Event("input", { bubbles: true }))
  await pause(60)
}

async function scriptPlayed(base: string) {
  const steps = scripts[base] ?? []
  await found('[data-decision-pill="talk"]:not([data-talk-phase="connecting"])')
  await pause(Math.max(0, ...steps.map((step) => step.afterMs)) + 120)
}

async function play() {
  const base = state.replace("-narrow", "")
  await found("[data-decisions-view]")
  switch (base) {
    case "folded": {
      const scroller = await found<HTMLElement>(".decisions-view-scroll")
      scroller.scrollTop = 0
      await pause(50)
      scroller.scrollTop = 240
      scroller.dispatchEvent(new Event("scroll"))
      return
    }
    case "listening":
    case "filled":
    case "held":
      await click("[data-decisions-talk-through]")
      await scriptPlayed(base)
      return
    case "transcript":
      await click("[data-decisions-talk-through]")
      await click("[data-decisions-transcript-toggle]")
      await scriptPlayed(base)
      return
    case "folder-typed":
      await click('[data-decisions-choice="Choose a folder"]')
      return
    case "folder-sending":
    case "folder":
    case "folder-chosen":
      await click('[data-decisions-choice="Choose a folder"]')
      await found('[role="option"]')
      if (base === "folder") return
      await click('[data-folder-window] [role="option"]')
      Array.from(document.querySelectorAll<HTMLElement>("[data-folder-window] button"))
        .find((each) => each.textContent === "Choose")
        ?.click()
      await found('[data-decisions-own="note"]')
      if (base === "folder-sending") await click("[data-decisions-send]")
      return
    case "rethink":
      await click("[data-decisions-rethink]")
      await found("[data-speak=idle]")
      await click("[data-speak]")
      await found("[data-speak=listening]")
      await click("[data-speak]")
      return
    case "why":
    case "offer":
    case "saved":
      await click('[data-decisions-choice="Retry in place"]')
      await click("[data-decisions-send]")
      await found("[data-decisions-why]")
      if (base === "why") return
      await type(
        "[data-decisions-why]",
        "A refund that waits a few minutes is fine here.",
      )
      await click("[data-decisions-why-save]")
      if (base === "saved") await click("[data-decisions-make-rule]")
      return
    case "overview":
    case "overview-filter":
    case "overview-project":
    case "overview-gateway":
    case "helper-settings":
    case "helper-project":
    case "helper-rules":
      await click('[data-decisions-place="overview"]')
      if (base === "overview-filter") await click("[data-decisions-project-button]")
      if (
        base === "overview-project" ||
        base === "helper-project" ||
        base === "helper-rules"
      )
        await click('[data-decisions-project-row="payments"] button')
      if (base === "overview-gateway")
        await click('[data-decisions-project-row="gateway"] button')
      if (base.startsWith("helper-")) await click("[data-decisions-helper-open]")
      if (base === "helper-rules") await click('[data-decisions-helper-line="rules"]')
      if (base === "helper-settings") await click('[data-decisions-helper-line="easy"]')
      return
    case "helper-change":
      await click("[data-decisions-helper-change]")
      return
  }
}

function Frame({ children }: { children: (decisions: DecisionSource) => ReactNode }) {
  const [made, setMade] = useState<ReturnType<typeof makeStore>>()
  useEffect(() => {
    void (async () => {
      const next = makeStore()
      await next.store.dispatch(loadWorkspace())
      next.store.dispatch(followWorkspace())
      await pause(50)
      setMade(next)
    })()
  }, [])
  useEffect(() => {
    if (!made) return
    void play().then(() => {
      document.documentElement.dataset.previewReady = ""
    })
  }, [made])
  return made ? <Provider store={made.store}>{children(made.decisions)}</Provider> : null
}

const folders = state === "folder-typed" ? undefined : sampleMachineFolders()

const dictation = sampleDictation({
  says: "The agent has the wrong release date; it is Monday, not Friday.",
})

function Preview() {
  const held = state.startsWith("held") || state === "folder-sending" ? 600_000 : 300
  return (
    <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
      <Frame>
        {(decisions) => (
          <MachineFoldersContext.Provider value={folders}>
            <DecisionsProvider source={decisions}>
              <DecisionPortsProvider insights={insights} call={call}>
                <DictationProvider dictation={dictation}>
                  <DecisionAnswersProvider holdMs={held}>
                    <div data-surface="window" style={{ minHeight: "100svh" }}>
                      <DecisionsHost
                        host="macos"
                        surface="window"
                        open
                        on={{ sessionId: firstId() }}
                        onClose={() => {}}
                        title="Decisions"
                      />
                    </div>
                  </DecisionAnswersProvider>
                </DictationProvider>
              </DecisionPortsProvider>
            </DecisionsProvider>
          </MachineFoldersContext.Provider>
        )}
      </Frame>
    </ClockProvider>
  )
}

const root = document.getElementById("root")
if (root) createRoot(root).render(<Preview />)
