import { useEffect, useState, type ReactNode } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import type { AgentsDescribeResult } from "@nessa/client"
import described from "../../../../protocol/defaults/agents-described-fixture.json"
import { learnAgents } from "../../../onboarding/model/onboarding"
import { ClockProvider } from "../../../clock"
import { makeDesktopStore } from "../../store"
import { createQuestionFlights } from "../../workspace/application/question-flights"
import { inMemorySource } from "../../workspace/adapters/in-memory/in-memory-source"
import { fixtureCatalog } from "../../workspace/adapters/in-memory/fixture-catalog"
import { sampleWorkspace } from "../../workspace/adapters/in-memory/sample-workspace"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import { defaultFilter } from "../../workspace/model/overview/filter"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../workspace/adapters/store/commands"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import type { OwnerAsk as Ask } from "../../workspace/model/workspace-index"
import { DecisionsProvider } from "../../workspace/ui/chrome/decisions-source"
import { DecisionAnswersProvider } from "../../workspace/ui/decisions/decision-answers"
import { DecisionsHost } from "../../workspace/ui/decisions/decisions-opening"
import { OwnerAsk } from "../../workspace/ui/transcript/owner-ask"
import { VoiceKeyDialog } from "../../settings/ui/voice-key-row"
import { DecisionCallMock, type DecisionCallView } from "../ui/decision-call"

learnAgents(described as AgentsDescribeResult)

const params = new URLSearchParams(location.search)
const state = params.get("state") ?? "idle"
document.documentElement.classList.toggle("dark", params.get("theme") !== "light")

const ask: Ask = {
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
  reason: "three of last week's failures were a refund arriving before its charge.",
  background:
    "The webhook handler in `billing/webhook.rs` writes each event in one transaction. When the database is busy the write times out and the event is dropped.\n\nLast week 41 events were dropped. Three of them were refunds whose charge had not been written yet.",
  steps: [
    "Read billing/webhook.rs and its tests",
    "Counted dropped events in last week's logs",
    "Checked how Stripe orders its retries",
  ],
}

const other: Ask = {
  askId: "b".repeat(32),
  question: "Keep the old invoice PDF layout for existing customers?",
  choices: [
    { label: "Keep it", consequence: "Old customers see the old layout." },
    { label: "Move everyone", consequence: "Everyone gets the new layout now." },
  ],
  recommended: 1,
  reason: "one layout is less to test.",
}

const you = (text: string) => ({ who: "person" as const, text })
const nessa = (text: string) => ({ who: "voice" as const, text })

const talk = [
  you("Why not just let Stripe retry? That costs us nothing."),
  nessa(
    "Stripe does retry for three days, but not in order. The agent found three refunds last week that arrived before their charge.",
  ),
]

const calls: Record<string, DecisionCallView | undefined> = {
  idle: undefined,
  key: undefined,
  connecting: {
    askId: ask.askId,
    phase: "connecting",
    status: "Connecting…",
    lines: [],
    microphoneOn: true,
  },
  listening: {
    askId: ask.askId,
    phase: "listening",
    status: "Listening",
    lines: talk,
    microphoneOn: true,
  },
  reading: {
    askId: ask.askId,
    phase: "reading",
    status: "Reading billing/webhook.rs…",
    lines: [...talk, you("Where does the handler give up today?")],
    microphoneOn: true,
  },
  picked: {
    askId: ask.askId,
    phase: "speaking",
    status: "Speaking",
    lines: [
      ...talk,
      you("Okay, the queue then."),
      nessa("I've picked Add a retry queue. Press Decide when you're happy with it."),
    ],
    microphoneOn: true,
    selected: 1,
  },
  transcript: {
    askId: ask.askId,
    phase: "listening",
    status: "Listening",
    lines: [
      you("What does the queue cost us to run?"),
      nessa(
        "One new table and a small worker. The chat says the worker runs inside the gateway, so nothing new to deploy.",
      ),
      ...talk,
      you("Where does the handler give up today?"),
      nessa(
        "Line 88 of billing/webhook.rs. It catches the timeout, logs it, and answers 200, so Stripe never retries.",
      ),
    ],
    microphoneOn: true,
  },
  settled: {
    askId: ask.askId,
    phase: "settled",
    status: "Decided on your phone: Add a retry queue",
    lines: [
      ...talk,
      nessa(
        "This one was just decided on your phone, so there's nothing left to pick here.",
      ),
    ],
    microphoneOn: true,
  },
  dropped: {
    askId: ask.askId,
    phase: "dropped",
    status: "The call dropped.",
    lines: [],
    microphoneOn: true,
    fix: "Call again",
  },
}

type Store = ReturnType<typeof makeDesktopStore>

function makeStore(): Store {
  const now = 1_000
  const seed = sampleWorkspace(now)
  const [first, second] = seed.index.sessions
  const sessions = seed.index.sessions.map((session) =>
    session.id === first?.id
      ? {
          ...session,
          status: "needs-you" as const,
          ask,
          title: "Billing webhooks",
          updatedAt: now - 300_000,
        }
      : session.id === second?.id
        ? {
            ...session,
            status: "needs-you" as const,
            ask: other,
            title: "Invoice PDFs",
            updatedAt: now - 60_000,
          }
        : { ...session, ask: undefined },
  )
  const source = inMemorySource(
    { now: () => now, after: () => () => {} },
    { ...seed, index: { ...seed.index, sessions } },
  )
  let next = 0
  const store = makeDesktopStore({
    workspace: source,
    now: () => now,
    newId: () => `id-${++next}`,
    measure: () => ({ width: 1100, height: 800, spare: 256 }),
    overviewFilter: { read: () => defaultFilter, write: () => {} },
    questionFlights: createQuestionFlights(),
  })
  store.dispatch(
    workspaceActions.catalogListed({
      gatewayId: LOCAL_GATEWAY_ID,
      catalog: fixtureCatalog,
    }),
  )
  return store
}

const firstId = () => sampleWorkspace(1_000).index.sessions[0]?.id ?? ""

function Frame({ children }: { children: (store: Store) => ReactNode }) {
  const [store, setStore] = useState<Store>()
  useEffect(() => {
    void (async () => {
      const made = makeStore()
      await made.dispatch(loadWorkspace())
      made.dispatch(followWorkspace())
      if (state === "card") made.dispatch(openSession({ sessionId: firstId() }))
      await new Promise((resolve) => setTimeout(resolve, 50))
      setStore(made)
    })()
  }, [])
  return store ? <Provider store={store}>{children(store)}</Provider> : null
}

function LateKeyDialog() {
  const [shown, setShown] = useState(false)
  useEffect(() => {
    const timer = setTimeout(() => setShown(true), 600)
    return () => clearTimeout(timer)
  }, [])
  return shown ? <VoiceKeyDialog forCall onClose={() => {}} /> : null
}

function Preview() {
  const call = calls[state]
  return (
    <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
      <DecisionCallMock call={call}>
        <Frame>
          {() =>
            state === "card" ? (
              <div style={{ maxWidth: 680, margin: "48px auto", padding: 16 }}>
                <OwnerAsk sessionId={firstId()} />
              </div>
            ) : (
              <DecisionsProvider source={undefined}>
                <DecisionAnswersProvider>
                  <DecisionsHost open on={{ sessionId: firstId() }} onClose={() => {}} />
                  {state === "key" ? <LateKeyDialog /> : null}
                </DecisionAnswersProvider>
              </DecisionsProvider>
            )
          }
        </Frame>
      </DecisionCallMock>
    </ClockProvider>
  )
}

const root = document.getElementById("root")
if (root) createRoot(root).render(<Preview />)
