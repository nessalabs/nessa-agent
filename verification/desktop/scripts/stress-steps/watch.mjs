import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { prompt, send, settled, watched } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "watches",
  default: 1,
  what: "turns where the agent follows a thread with more reads at once than one conversation may hold",
  shuffled: 110,
}

/**
 * watch: the agent reads a new thread with more reads at once than
 * one conversation may hold: some wait, the rest are refused,
 * and a read after them is taken again
 */
export default async function watchStep(run, step, failures) {
  const text = prompt(run, STRESS.watch, step)
  const seen = await send(run, run.main.id, text, failures)
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  if (turn) watched(turn, failures)
}
