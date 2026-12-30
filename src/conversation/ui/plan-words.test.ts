import { expect, it } from "vitest"
import { planProgress } from "@nessa-ui/react/plan-steps"
import type { AgentPlan } from "../model"
import { planWords } from "./plan-words"

type Status = AgentPlan["steps"][number]["status"]

const plan = (running: boolean, ...statuses: Status[]): AgentPlan => ({
  version: "turn/1",
  turnId: "turn",
  running,
  steps: statuses.map((status, index) => ({ text: `step ${index + 1}`, status })),
})

it.each<[string, AgentPlan, string, string | undefined]>([
  [
    "the step at work",
    plan(true, "done", "in_progress", "pending"),
    "Step 2 of 3",
    "step 2",
  ],
  ["the next one between steps", plan(true, "done", "pending"), "Step 2 of 2", "step 2"],
  [
    "a failure that waits",
    plan(true, "failed", "pending"),
    "Step 1 could not be done",
    "step 1",
  ],
  [
    "the step after a failure",
    plan(true, "failed", "in_progress"),
    "Step 2 of 2",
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
  ["every step done", plan(false, "done", "done"), "All 2 steps done", undefined],
  ["one step done", plan(false, "done"), "The step is done", undefined],
  [
    "steps left out on purpose",
    plan(false, "done", "skipped"),
    "1 done, 1 skipped",
    undefined,
  ],
])("says %s (CHATVIEW-012)", (_name, shown, place, step) => {
  expect(planWords(shown)).toEqual(step === undefined ? { place } : { place, step })
})

it("names the step the list opens at, for every plan of up to four steps (CHATVIEW-012)", () => {
  const statuses: Status[] = ["pending", "in_progress", "done", "failed", "skipped"]
  let lists: Status[][] = [[]]
  for (let length = 1; length <= 4; length += 1) {
    lists = lists.flatMap((list) => statuses.map((status) => [...list, status]))
    for (const list of lists)
      for (const running of [true, false]) {
        const shown = plan(running, ...list)
        const { finished, focus } = planProgress(shown.steps, running)
        const { place, step } = planWords(shown)
        expect(step).toBe(finished ? undefined : `step ${focus + 1}`)
        expect(place.startsWith("Stopped")).toBe(
          !running && !finished && !list.includes("failed"),
        )
      }
  }
})
