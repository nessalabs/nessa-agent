import assert from "node:assert/strict"
import type { WorkflowForm, WorkflowRun } from "@nessa/client/internal"
import type { PersonClient } from "../src/api.ts"
import { waitFor } from "../src/index.ts"

export const says = (text: string) => ({
  steps: [{ do: "text", chunks: [text] }, { do: "end" }],
})

export const uses = (tool: string, args: Record<string, unknown>) => ({
  do: "tool",
  title: tool,
  call: { server: "nessa-workflows", tool, arguments: args },
  save: tool,
})

export const REFUNDS: WorkflowForm = {
  name: "Refunds",
  steps: [
    { stepId: "start", name: "Start", kind: "start" },
    {
      stepId: "read",
      name: "Read the message",
      kind: "script",
      code: "({ start }) => ({ paid: start.paid, upset: start.text.includes('angry') })",
    },
    {
      stepId: "upset",
      name: "Check",
      kind: "if",
      text: "the customer is upset",
      code: "({ steps }) => steps.read.upset",
    },
    { stepId: "sorry", name: "Write a reply", kind: "agent", text: "Say sorry." },
    { stepId: "pay", name: "Pay it back?", kind: "ask", text: "Pay it back?" },
    {
      stepId: "paid",
      name: "Note it",
      kind: "script",
      code: "({ steps }) => steps.read.paid",
    },
    { stepId: "end", name: "Stop here", kind: "stop" },
  ],
  links: [
    { from: "start", to: "read" },
    { from: "read", to: "upset" },
    { from: "upset", to: "sorry", when: "yes" },
    { from: "upset", to: "end", when: "no" },
    { from: "sorry", to: "pay" },
    { from: "pay", to: "paid", when: "yes" },
    { from: "pay", to: "end", when: "no" },
  ],
}

export async function runOnce(
  client: PersonClient,
  runId: string,
  is: (run: WorkflowRun) => boolean,
  abort: AbortSignal,
  what: string,
): Promise<WorkflowRun> {
  const run = await waitFor(
    () => client.workflows.getRun({ runId }),
    (now) => is(now) || !["running", "stopping"].includes(now.standing),
    abort,
    what,
  )
  assert.ok(is(run), `${what}: ${JSON.stringify(run)}`)
  return run
}

export const standings = (run: WorkflowRun) =>
  Object.fromEntries(run.steps.map(({ stepId, standing }) => [stepId, standing]))
