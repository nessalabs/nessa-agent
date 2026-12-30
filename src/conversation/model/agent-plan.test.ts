import { expect, it } from "vitest"
import { sameAgentPlan, type AgentPlan } from "./agent-plan"

type Status = AgentPlan["steps"][number]["status"]

const plan = (running: boolean, ...statuses: Status[]): AgentPlan => ({
  version: "turn/1",
  turnId: "turn",
  running,
  steps: statuses.map((status, index) => ({ text: `step ${index + 1}`, status })),
})

it("knows a plan is the same until a new call or its end (CHATVIEW-012)", () => {
  const shown = plan(true, "pending")
  expect(sameAgentPlan(shown, plan(true, "pending"))).toBe(true)
  expect(sameAgentPlan(shown, { ...shown, version: "turn/2" })).toBe(false)
  expect(sameAgentPlan(shown, { ...shown, running: false })).toBe(false)
  expect(sameAgentPlan(shown, undefined)).toBe(false)
  expect(sameAgentPlan(undefined, undefined)).toBe(true)
})
