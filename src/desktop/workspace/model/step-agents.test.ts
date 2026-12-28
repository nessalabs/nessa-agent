import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  pickedSteps,
  readingStepAgents,
  restingSteps,
  shownStepAgents,
  stepAgentsReducer,
  suggestedProviders,
  workSteps,
  type StepAgent,
  type StepAgentsEvent,
  type StepAgentsState,
  type StepPick,
} from "./step-agents"

const opus: StepPick = {
  model: { provider: "anthropic", modelId: "opus" },
  level: "medium",
}
const gpt: StepPick = { model: { provider: "openai", modelId: "gpt" }, level: "medium" }

const suggested = workSteps.map((step): StepAgent => ({
  step,
  suggested: step.endsWith("review") ? gpt : opus,
  used: step.endsWith("review") ? gpt : opus,
}))
const reading = (state: StepAgentsState) => shownStepAgents(state)
const at = (agents: readonly StepAgent[], step: StepAgent["step"]) =>
  agents.find((each) => each.step === step)

const events = (state: StepAgentsState): readonly StepAgentsEvent[] => {
  const pending = state.kind === "read" ? state.pending : []
  const next = (pending.at(-1)?.seq ?? 0) + 1
  return [
    { type: "asked" },
    { type: "answered", agents: suggested },
    { type: "unanswered" },
    { type: "pick", seq: next, change: { steps: ["work"], pick: gpt } },
    { type: "pick", seq: next, change: { steps: ["work"] } },
    ...[0, pending[0]?.seq ?? 0].flatMap((seq): StepAgentsEvent[] => [
      { type: "saved", seq, agents: suggested },
      { type: "refused", seq, failure: "unavailable" },
    ]),
  ]
}

describe("who does each step, in a project's settings", () => {
  it("[WHODOES-010|property|the-last-pick-shows] a step shows the person's last pick until it is answered", () => {
    const result = checkReachable<StepAgentsState, StepAgentsEvent>({
      initial: readingStepAgents,
      actions: events,
      step: stepAgentsReducer,
      maxDepth: 6,
      invariants: [
        {
          name: "the last pick on its way is what its step shows",
          check: (state) => {
            if (state.kind !== "read") return true
            const last = state.pending.at(-1)
            const work = at(reading(state), "work")
            return last === undefined || work?.picked === last.change.pick
          },
        },
        {
          name: "with nothing on its way, every step is as answered",
          check: (state) =>
            state.kind !== "read" ||
            state.pending.length > 0 ||
            reading(state) === state.answered,
        },
        {
          name: "every step stays listed, in the order the work goes",
          check: (state) =>
            state.kind !== "read" ||
            reading(state)
              .map(({ step }) => step)
              .join() === workSteps.join(),
        },
      ],
    })
    expect(result.violation).toBeUndefined()
  })

  it("[WHODOES-010|unit|a-refusal-says-why] a refused pick goes back and says why, until the next", () => {
    const read = stepAgentsReducer(readingStepAgents, {
      type: "answered",
      agents: suggested,
    })
    const picked = stepAgentsReducer(read, {
      type: "pick",
      seq: 1,
      change: { steps: ["work"], pick: gpt },
    })
    expect(at(reading(picked), "work")).toEqual({
      step: "work",
      suggested: opus,
      picked: gpt,
      used: gpt,
    })
    expect(pickedSteps(reading(picked))).toEqual(["work"])
    const refused = stepAgentsReducer(picked, {
      type: "refused",
      seq: 1,
      failure: "invalid",
    })
    expect(reading(refused)).toEqual(suggested)
    const reread = stepAgentsReducer(refused, { type: "answered", agents: suggested })
    expect(reread).toMatchObject({ failure: "invalid" })
    const again = stepAgentsReducer(reread, {
      type: "pick",
      seq: 2,
      change: { steps: ["docs"], pick: gpt },
    })
    expect(again).not.toHaveProperty("failure")
  })

  it("[WHODOES-010|unit|the-note] names who is suggested, and the picks that can't start", () => {
    expect(suggestedProviders(suggested)).toEqual(["anthropic", "openai"])
    expect(restingSteps(suggested)).toEqual([])
    const resting = suggested.map((each) =>
      each.step === "docs" ? { ...each, picked: gpt } : each,
    )
    expect(restingSteps(resting)).toEqual(["docs"])
  })
})
