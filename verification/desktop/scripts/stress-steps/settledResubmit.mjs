import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "settledResubmits",
  default: 1,
  what: "a prepared submission sent again after its turn settled, as a client retries a send whose answer it lost, answers the same turn and starts no second one",
  after: 310,
}

/**
 * settledResubmit: one prepared submission is sent, its turn settles, and
 * the same submission is sent again. The second answer names the first
 * turn, and the conversation holds that message once.
 */
export default async function settledResubmitStep(run, step, failures) {
  const earlier = prompt(run, STRESS.reply, step, " earlier")
  const seen = await send(run, run.main.id, earlier, failures)
  const { turn } = await settled(run, run.main.id, seen, earlier, "completed", failures)
  if (!turn) return
  const retried = prompt(run, STRESS.reply, step, " retried")
  const prepared = run.client.conversation.prepare(run.main.id, retried)
  const first = await run.client.conversation.submit(prepared)
  const { turn: settledTurn } = await settled(
    run,
    run.main.id,
    new Set([...seen, turn.executionId]),
    retried,
    "completed",
    failures,
  )
  if (!settledTurn) return
  const again = await run.client.conversation.submit(prepared)
  if (again.executionId !== first.executionId)
    failures.push(
      `the retried submission became turn ${again.executionId}, not ${first.executionId}`,
    )
}
