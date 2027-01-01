import { useRef, useState, type ComponentProps } from "react"
import { Provider } from "react-redux"
import { OpenCards, Transcript, writtenContent, type AgentView } from "../../conversation"
import { makeStore } from "../../store"

type Conversation = ComponentProps<typeof Transcript>["conversation"]

const minute = 60_000

const timer = (viewId: string, label: string, endsAtMs: number): AgentView => ({
  viewId,
  version: "1.0",
  state: "open",
  kind: "timer",
  timer: { label, seconds: 3_600 },
  clock: { state: "running", revision: 1, lengthMs: 60 * minute, endsAtMs },
  fallback: label,
})

const rang = (viewId: string, label: string): AgentView => ({
  ...timer(viewId, label, 0),
  clock: {
    state: "finished",
    revision: 2,
    lengthMs: 5 * minute,
    endsAtMs: 0,
    openUntilMs: 60 * minute,
  },
})

const message = (viewId: string, to: string, text: string): AgentView => ({
  viewId,
  version: "1.0",
  state: "open",
  kind: "message",
  message: { to, text },
  actions: [
    { id: "send", label: "Send", answer: "Send it." },
    { id: "cancel", label: "Cancel", answer: "Don’t send it." },
  ],
  fallback: text,
})

const oven = timer("oven", "Take the bread out", 27 * minute)
const priya = message("priya", "Priya", "What’s your ETA? Anubhav is there in an hour.")

const cases: Record<string, { views: AgentView[]; queued?: number }> = {
  one: { views: [priya] },
  two: { views: [oven, priya] },
  rang: { views: [priya, rang("tea", "Tea")] },
  many: { views: [oven, timer("wash", "Laundry", 41 * minute), priya], queued: 2 },
  queued: { views: [], queued: 1 },
}

const talk =
  "Two things are on your calendar: dinner with Anubhav at 7:30 PM, a ten minute walk from you, and a call with the team at 9:00 PM.\n\nThe rain should stop around 7, so the walk stays dry.\n\n"

const chat = (views: AgentView[], queued: number): Conversation =>
  ({
    id: "preview",
    title: "Plans for tonight",
    phase: "idle",
    draft: [],
    remote: {
      transcriptState: "complete",
      queueComplete: true,
      truncated: false,
      lifecycle: { phase: "attached" },
      pending: Array.from({ length: queued }, (_, at) => ({
        turnId: `queued-${at}`,
        text: `Queued message ${at + 1}`,
        attachments: [],
        mode: "queued",
      })),
      artifacts: [],
      notes: [],
      permissions: [],
      reviewsWaiting: [],
      questions: [],
      questionsWaiting: [],
      tools: [],
    },
    turns: [
      ...views.map((view) => ({ id: view.viewId, view, text: "Here it is." })),
      { id: "after", view: undefined, text: talk.repeat(4) },
    ].flatMap(({ id, view, text }) => [
      {
        id: `${id}:user`,
        from: "user",
        content: writtenContent("What about tonight?"),
        turnId: id,
        receipt: "delivered",
      },
      {
        id: `${id}:assistant`,
        from: "assistant",
        text,
        status: "completed",
        turnId: id,
        ...(view ? { views: [view] } : {}),
        parts: [{ offset: 0, kind: "text", toolId: "", noticeId: "", text }],
      },
    ]),
  }) as unknown as Conversation

const store = makeStore()

export function OpenCardsPreview({ name }: { name: string }) {
  const region = useRef<HTMLDivElement>(null)
  const { views, queued = 0 } = (Object.hasOwn(cases, name) && cases[name]) || {
    views: [],
  }
  const conversation = chat(views, queued)
  const [hidden, setHidden] = useState<readonly string[]>([])
  return (
    <Provider store={store}>
      <div className="flex h-[calc(100vh-5.25rem)] flex-col">
        <div ref={region} className="relative -mx-4 flex min-h-0 flex-1 flex-col">
          <Transcript
            conversation={conversation}
            ground="ink"
            animateMount={false}
            streamText={false}
            emptyState={false}
            statusLabel=""
            gatewayAvailable
            agentName="Claude"
            onOpenPaste={() => {}}
            onOpenQuote={() => {}}
            onSendAgain={() => {}}
          />
        </div>
        <OpenCards
          conversation={conversation}
          gatewayAvailable
          chat={region}
          hidden={hidden}
          onHide={(mark) => setHidden((marks) => [...marks, mark])}
          onReturnFocus={() => {}}
        />
      </div>
    </Provider>
  )
}
