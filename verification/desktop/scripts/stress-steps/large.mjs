import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { answerCard, expectShown, prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "large",
  default: 1,
  what: "turns that ask one review larger than the old 16 KB limit",
  shuffled: 170,
  asks: "notFull",
}

/**
 * large: one review larger than the old 16 KB display limit
 */
export default async function largeStep(run, step, failures) {
  const text = prompt(run, STRESS.large, step)
  const seen = await send(run, run.main.id, text, failures)
  await answerCard(run, run.main.id, step.answer, failures, "A large review")
  await settled(run, run.main.id, seen, text, "completed", failures)
  await expectShown(
    run.page,
    step.answer === "allow" ? SAYS.allowed : SAYS.denied,
    failures,
  )
}
