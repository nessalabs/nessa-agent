import { expect, it } from "vitest"
import {
  checkReachable,
  type Invariant,
} from "../../../../../src/desktop/model/check-reachable"
import { justHeard, stepSilence, type Quiet, type Silence } from "./silence"

type World = {
  readonly silence: Silence
  readonly quiet: Quiet
  readonly gatewayAnswers: boolean
  readonly awakeStepsSinceAsked: number
  readonly slept: boolean
}
type Action = "step" | "step after sleep" | "heard" | "gateway goes away"

const actionsOf = (world: World): readonly Action[] => {
  if (world.quiet === "gone") return []
  const answerIsDue =
    world.gatewayAnswers && world.silence.asked && world.awakeStepsSinceAsked === 1
  return [
    ...(answerIsDue ? [] : ["step" as const]),
    ...(world.slept ? [] : ["step after sleep" as const]),
    ...(world.gatewayAnswers ? ["heard" as const, "gateway goes away" as const] : []),
  ]
}

const start: World = {
  silence: justHeard,
  quiet: "wait",
  gatewayAnswers: true,
  awakeStepsSinceAsked: 0,
  slept: false,
}

const act = (world: World, action: Action): World => {
  if (action === "heard") return { ...start }
  if (action === "gateway goes away") return { ...world, gatewayAnswers: false }
  const slept = action === "step after sleep"
  const { silence, quiet } = stepSilence(world.silence, 0)
  if (quiet === "ask")
    return { ...world, silence, quiet, awakeStepsSinceAsked: 0, slept: false }
  return {
    ...world,
    silence,
    quiet,
    awakeStepsSinceAsked: world.awakeStepsSinceAsked + (slept ? 0 : 1),
    slept: world.slept || slept,
  }
}

const invariants: readonly Invariant<World, Action>[] = [
  {
    name: "a gateway that answers within ten seconds awake is kept",
    check: (world) => world.quiet !== "gone" || !world.gatewayAnswers,
  },
  {
    name: "nobody is given up unasked",
    check: (world) => world.quiet !== "gone" || world.silence.asked,
  },
  {
    name: "silence lasts at most seven steps",
    check: (world) =>
      world.silence.quietSteps <= (world.silence.asked ? 3 : 4) &&
      (world.silence.quietSteps < 3 || !world.silence.asked || world.quiet === "gone"),
  },
]

it("[CALL-012|test|slept] keeps every gateway that answers, also when the computer slept, and gives up every one that does not", () => {
  const result = checkReachable<World, Action>({
    initial: start,
    actions: actionsOf,
    step: act,
    invariants,
  })
  expect(result).toMatchObject({ ok: true, truncated: false })
  expect(result.visited).toBeGreaterThan(20)
})

it("[CALL-012|test|long-upload] waits a step longer for each 40 kB still on its way", () => {
  let silence: Silence = { quietSteps: 0, asked: true }
  const quiets = Array.from({ length: 5 }, () => {
    const told = stepSilence(silence, 80_000)
    silence = told.silence
    return told.quiet
  })
  expect(quiets).toEqual(["wait", "wait", "wait", "wait", "gone"])
})
