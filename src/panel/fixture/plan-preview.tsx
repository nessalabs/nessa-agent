import { useState } from "react"
import type { AgentPlan, AgentView } from "../../conversation"
import { ChatPreview } from "./chat-preview"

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

const inflation: AgentPlan["steps"] = [
  { text: "Find the latest price report", status: "done" },
  { text: "Check it against the bureau's own table", status: "done" },
  { text: "Work out the yearly change", status: "done" },
]

const number = (figure: AgentView["figure"]): AgentView => ({
  viewId: "number",
  version: "1.0",
  state: "open",
  kind: "figure",
  figure,
  fallback: "US annual inflation: 3.7%",
})

const rate = number({
  value: "3.7%",
  label: "US annual inflation",
  period: "November 2026",
  source: "Bureau of Labor Statistics",
})

const answers: Record<string, { plan?: AgentPlan["steps"]; view: AgentView }> = {
  number: { plan: inflation, view: rate },
  alone: { view: rate },
  longest: {
    plan: inflation,
    view: number({
      value: "$1,240,000,000,000.00 USD",
      label: "Everything the federal government owes to foreign holders",
      period: "The twelve months that ended on 30 November 2026",
      source: "Board of Governors of the Federal Reserve System, Z.1",
    }),
  },
}

function NumberPreview({ plan, view }: { plan?: AgentPlan["steps"]; view: AgentView }) {
  const [ready, setReady] = useState(!plan)
  return (
    <>
      <ChatPreview
        asked="US inflation 2026"
        answered="Prices rose a little faster than in October, mostly because of petrol and rent."
        running={!ready}
        shows={{
          ...(plan && {
            plan: {
              version: ready ? "run/2" : "run/1",
              turnId: "run",
              running: !ready,
              steps: ready
                ? plan
                : plan.map((step, index) =>
                    index === plan.length - 1 ? { ...step, status: "in_progress" } : step,
                  ),
            },
          }),
          ...(ready && { views: [view] }),
        }}
      />
      {ready ? null : (
        <button type="button" data-finish="" onClick={() => setReady(true)}>
          Finish
        </button>
      )}
    </>
  )
}

export function PlanPreview({ name }: { name: string }) {
  const answer = Object.hasOwn(answers, name) ? answers[name] : undefined
  if (answer) return <NumberPreview {...answer} />
  const plan = Object.hasOwn(plans, name) ? plans[name] : plans["running"]
  return (
    <ChatPreview
      asked="walk me through descaling my coffee machine"
      answered="Let's go through it together."
      running={plan?.running ?? false}
      shows={{ plan: { version: "run/1", turnId: "run", ...plan } }}
    />
  )
}
