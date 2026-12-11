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
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../workspace/adapters/store/commands"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { emptyTranscript } from "../../workspace/model/transcript"
import type { OwnerAsk as Ask } from "../../workspace/model/workspace-index"
import {
  fakeSource,
  settle,
  summary,
  testIndex,
  testStore,
} from "../../workspace/testing"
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
    "Stripe does retry for three days, but not in order. In the chat, Claude found three refunds last week that arrived before their charge.",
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

function Frame({
  children,
}: {
  children: (store: ReturnType<typeof testStore>) => ReactNode
}) {
  const [store, setStore] = useState<ReturnType<typeof testStore>>()
  useEffect(() => {
    void (async () => {
      const index = testIndex()
      const source = fakeSource({
        ...index,
        sessions: index.sessions.map((session) =>
          session.id === "a"
            ? summary("a", "desktop", 100, "needs-you", {
                ask,
                title: "Billing webhooks",
              })
            : session.id === "b"
              ? summary("b", "desktop", 200, "needs-you", {
                  ask: other,
                  title: "Invoice PDFs",
                })
              : session,
        ),
      })
      const made = testStore(source)
      await made.dispatch(loadWorkspace())
      made.dispatch(followWorkspace())
      if (state === "card") {
        const transcript = { ...emptyTranscript("a"), revision: 1 }
        source.transcripts.set("a", transcript)
        made.dispatch(openSession({ sessionId: "a" }))
        made.dispatch(workspaceActions.transcriptLoaded({ transcript }))
      }
      await settle()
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
                <OwnerAsk sessionId="a" />
              </div>
            ) : (
              <DecisionsProvider source={undefined}>
                <DecisionAnswersProvider>
                  <DecisionsHost open on={{ sessionId: "a" }} onClose={() => {}} />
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
