import type { ComponentProps } from "react"
import { Provider } from "react-redux"
import { textContent, Transcript, type AgentPlan } from "../../conversation"
import { makeStore } from "../../store"

type Conversation = ComponentProps<typeof Transcript>["conversation"]

const steps: AgentPlan["steps"] = [
  { text: "Empty the tank and fill it with descaler", status: "done" },
  { text: "Run half of it through the brew head", status: "in_progress" },
  { text: "Wait 15 minutes", status: "pending" },
  { text: "Rinse twice with clean water", status: "pending" },
]

const plans: Record<string, Omit<AgentPlan, "version" | "turnId">> = {
  running: { steps, running: true },
  done: { steps: steps.map((step) => ({ ...step, status: "done" })), running: false },
  failed: {
    steps: steps.map((step, index) =>
      index === 0
        ? step
        : index === 1
          ? { ...step, status: "failed", note: "The pump light stayed red." }
          : { ...step, status: "pending" },
    ),
    running: false,
  },
  long: {
    steps: Array.from({ length: 30 }, (_, index) => ({
      text: `Check file ${index + 1} and move anything that still names the old release folder`,
      status: index < 11 ? "done" : index === 11 ? "in_progress" : "pending",
    })),
    running: true,
  },
}

function planned(name: string): Conversation {
  const plan = Object.hasOwn(plans, name) ? plans[name] : plans["running"]
  return {
    id: "planned",
    title: "Descale",
    phase: "idle",
    draft: [],
    remote: {
      transcriptState: "complete",
      queueComplete: true,
      truncated: false,
      lifecycle: { phase: "attached" },
      pending: [],
      artifacts: [],
      notes: [],
      permissions: [],
      reviewsWaiting: [],
      questions: [],
      questionsWaiting: [],
      tools: [],
    },
    turns: [
      {
        id: "run:user",
        from: "user",
        content: textContent("walk me through descaling my coffee machine"),
        turnId: "run",
        receipt: "delivered",
      },
      {
        id: "run:assistant",
        from: "assistant",
        text: "Let's go through it together.",
        status: plan?.running ? "running" : "completed",
        turnId: "run",
        plan: { version: "run/1", turnId: "run", ...plan },
        parts: [
          {
            offset: 0,
            kind: "text",
            toolId: "",
            noticeId: "",
            text: "Let's go through it together.",
          },
        ],
      },
    ],
  } as unknown as Conversation
}

export function PlanPreview({ name }: { name: string }) {
  return (
    <Provider store={makeStore()}>
      <div className="flex min-h-0 flex-1 flex-col">
        <Transcript
          conversation={planned(name)}
          ground="ink"
          animateMount={false}
          streamText={false}
          emptyState={false}
          statusLabel=""
          gatewayAvailable
          agentName="Claude"
          onOpenPaste={() => {}}
          onSendAgain={() => {}}
        />
      </div>
    </Provider>
  )
}
