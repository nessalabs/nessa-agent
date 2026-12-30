import type { AgentPlan } from "../../conversation"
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

export function PlanPreview({ name }: { name: string }) {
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
