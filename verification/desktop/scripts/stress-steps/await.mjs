import { awaitThread } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "awaits",
  default: 1,
  what: "turns that hand work to another thread and wait for its reply in one subscribe call",
  shuffled: 100,
}

/**
 * await: the agent messages a thread and waits for it with one
 * subscribe call naming the sent turn: the thread's reply comes
 * back in that call, and no report follows. The thread names
 * where it runs; made from a channel's chat (the `channel`
 * step), it is still listed in that channel
 */
export default async function awaitStep(run, step, failures) {
  await awaitThread(run, step, run.main.id, failures)
}
