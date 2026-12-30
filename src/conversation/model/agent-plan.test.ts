import { expect, it } from "vitest"
import { planWords, sameAgentPlan, type AgentPlan } from "./agent-plan"

type Status = AgentPlan["steps"][number]["status"]

const plan = (running: boolean, ...statuses: Status[]): AgentPlan => ({
  version: "turn/1",
  turnId: "turn",
  running,
  steps: statuses.map((status, index) => ({ text: `step ${index + 1}`, status })),
})

it.each<[string, AgentPlan, string, string]>([
  [
    "the step at work",
    plan(true, "done", "in_progress", "pending"),
    "Step 2 of 3",
    "step 2",
  ],
  ["the next one between steps", plan(true, "done", "pending"), "Step 2 of 2", "step 2"],
  [
    "the next one after a failure it goes on from",
    plan(true, "failed", "pending"),
    "Step 2 of 2",
    "step 2",
  ],
  [
    "a failure with nothing left to do",
    plan(true, "done", "failed"),
    "Step 2 could not be done",
    "step 2",
  ],
  [
    "a failure once the turn is over",
    plan(false, "failed", "pending"),
    "Step 1 could not be done",
    "step 1",
  ],
  [
    "where it stopped",
    plan(false, "done", "in_progress"),
    "Stopped at step 2 of 2",
    "step 2",
  ],
  ["every step done", plan(false, "done", "done"), "All 2 steps done", "step 2"],
  ["one step done", plan(false, "done"), "The step is done", "step 1"],
  [
    "steps left out on purpose",
    plan(false, "done", "skipped"),
    "1 step done, 1 skipped",
    "step 2",
  ],
])("says %s (CHATVIEW-012)", (_name, shown, place, step) => {
  expect(planWords(shown)).toEqual({ place, step })
})

it("gives every plan of up to four steps words of its own (CHATVIEW-012)", () => {
  const statuses: Status[] = ["pending", "in_progress", "done", "failed", "skipped"]
  let lists: Status[][] = [[]]
  for (let length = 1; length <= 4; length += 1) {
    lists = lists.flatMap((list) => statuses.map((status) => [...list, status]))
    for (const list of lists)
      for (const running of [true, false]) {
        const { place, step } = planWords(plan(running, ...list))
        const settled = list.every((status) => status === "done" || status === "skipped")
        expect(/done(, \d skipped)?$/.test(place) && !place.includes("not")).toBe(settled)
        expect(place.startsWith("Stopped")).toBe(
          !running && !settled && !list.includes("failed"),
        )
        expect(step).toMatch(/^step \d$/)
      }
  }
})

it("knows a plan is the same until a new call or its end (CHATVIEW-012)", () => {
  const shown = plan(true, "pending")
  expect(sameAgentPlan(shown, plan(true, "pending"))).toBe(true)
  expect(sameAgentPlan(shown, { ...shown, version: "turn/2" })).toBe(false)
  expect(sameAgentPlan(shown, { ...shown, running: false })).toBe(false)
  expect(sameAgentPlan(shown, undefined)).toBe(false)
  expect(sameAgentPlan(undefined, undefined)).toBe(true)
})
