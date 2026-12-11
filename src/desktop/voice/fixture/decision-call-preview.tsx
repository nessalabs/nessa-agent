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
import type { WatchedVoiceKey } from "../adapters/watched-voice-key"
import type { RealtimeConnection, RealtimeEvent } from "../application/ports"
import { VoiceController } from "../application/voice-controller"
import { VoiceProvider } from "../ui/voice-context"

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

/** A call that connects at once and does what the page asks of it. */
class PreviewConnection implements RealtimeConnection {
  private listen: (event: RealtimeEvent) => void = () => {}
  private closed: () => void = () => {}
  send(): void {}
  onEvent(listener: (event: RealtimeEvent) => void): void {
    this.listen = listener
  }
  onClosed(listener: () => void): void {
    this.closed = listener
  }
  levels() {
    return { input: 0, output: 0 }
  }
  setMicrophone(): void {}
  setSpeaker(): void {}
  check() {
    return Promise.resolve({
      answered: true,
      microphoneLive: true,
      audioSent: true,
      microphoneSound: true,
    })
  }
  close(): void {}
  /** The voice calls one of its tools. */
  calls(name: string, given: Record<string, unknown>): void {
    this.listen({
      type: "response.done",
      response: {
        status: "completed",
        output: [
          {
            type: "function_call",
            name,
            call_id: `call-${name}`,
            arguments: JSON.stringify(given),
          },
        ],
      },
    })
  }
  drop(): void {
    this.closed()
  }
}

const connection = new PreviewConnection()
const transport = { connect: () => Promise.resolve(connection) }
const never = <T,>() => new Promise<T>(() => {})

const controller = new VoiceController({
  gateway: {
    startCall: () =>
      state === "connecting"
        ? never()
        : Promise.resolve({
            transport: "scripted",
            callUrl: "ws://preview.invalid",
            clientSecret: "preview",
            expiresAt: 0,
            model: "preview",
            grantId: "00000000-0000-4000-8000-000000000000",
          }),
    read: () => never(),
  },
  transports: { webrtc: transport, scripted: transport },
  conversations: () => ({
    send: () => never(),
    stop: () => Promise.resolve(false),
    recentTurns: () => "",
    turnState: () => ({ kind: "absent" }),
    onChange: () => () => {},
  }),
  timers: {
    setTimeout: (run, ms) => window.setTimeout(run, ms),
    clearTimeout: (handle) => window.clearTimeout(handle as number),
  },
})

const noKey: WatchedVoiceKey = {
  read: () => Promise.resolve({ kind: "read", keySaved: false }),
  save: () => Promise.resolve({ kind: "read", keySaved: true }),
  forget: () => Promise.resolve({ kind: "read", keySaved: false }),
  known: () => false,
  missing: () => {},
}

/** Presses the call toggle as the person would, once it shows, then plays the state's part of the call. */
function usePlayed() {
  useEffect(() => {
    if (state === "idle" || state === "card") return
    let timer = 0
    const press = () => {
      const toggle = document.querySelector<HTMLButtonElement>("[data-decision-talk]")
      if (!toggle) {
        timer = window.setTimeout(press, 50)
        return
      }
      toggle.click()
      timer = window.setTimeout(() => {
        if (state === "reading")
          connection.calls("read_file", { path: "billing/webhook.rs" })
        if (state === "picked") connection.calls("pick_choice", { choice: 2 })
        if (state === "dropped") connection.drop()
      }, 50)
    }
    press()
    return () => window.clearTimeout(timer)
  }, [])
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

function Played({ children }: { children: ReactNode }) {
  usePlayed()
  return children
}

function Preview() {
  return (
    <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
      <VoiceProvider controller={controller} keys={state === "key" ? noKey : undefined}>
        <Frame>
          {() => (
            <DecisionsProvider source={undefined}>
              <DecisionAnswersProvider>
                <div data-surface="window" style={{ minHeight: "100svh" }}>
                  <Played>
                    {state === "card" ? (
                      <div style={{ maxWidth: 680, margin: "48px auto", padding: 16 }}>
                        <OwnerAsk sessionId={firstId()} />
                      </div>
                    ) : (
                      <DecisionsHost
                        open
                        on={{ sessionId: firstId() }}
                        onClose={() => {}}
                      />
                    )}
                  </Played>
                </div>
              </DecisionAnswersProvider>
            </DecisionsProvider>
          )}
        </Frame>
      </VoiceProvider>
    </ClockProvider>
  )
}

const root = document.getElementById("root")
if (root) createRoot(root).render(<Preview />)
