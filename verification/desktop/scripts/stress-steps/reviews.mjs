import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { answerCard, expectShown, prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "reviews",
  default: 20,
  what: "reviews one turn asks in a row (past the old limit of 16)",
  shuffled: 680,
  asks: "notFull",
  make: (knobs) => (knobs.reviews > 0 ? [{ kind: "reviews" }] : []),
}

/**
 * reviews: one turn asks `--reviews` reviews in a row, each a card
 */
export default async function reviewsStep(run, step, failures) {
  const text = prompt(run, STRESS.reviews, step)
  const seen = await send(run, run.main.id, text, failures)
  const count = run.knobs.reviews
  for (let n = 1; n <= count && failures.length === 0; n += 1)
    await answerCard(run, run.main.id, "allow", failures, `Review ${n} of ${count}`)
  await settled(run, run.main.id, seen, text, "completed", failures, 120)
  await expectShown(run.page, SAYS.reviewed, failures)
}
