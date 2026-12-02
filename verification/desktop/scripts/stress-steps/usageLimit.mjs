import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { expectShown, prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "usageLimits",
  default: 1,
  what: "turns a usage limit ends, each showing the card and followed by another message",
  shuffled: 50,
  replyAfter: true,
}

/**
 * usageLimit: the turn ends in a usage limit; the card shows, the project
 * preference is turned on and back off, and the turn is not resumed
 */
export default async function usageLimitStep(run, step, failures) {
  const text = prompt(run, STRESS.limit, step)
  const seen = await send(run, run.main.id, text, failures)
  const settledTurn = await settled(run, run.main.id, seen, text, "failed", failures)
  if (!settledTurn.turn) return
  const limit = settledTurn.turn.usageLimit
  if (!limit || limit.provider !== run.stack.agent || limit.recovery !== "unknown")
    failures.push(
      `the turn is not an unknown ${run.stack.agent} usage limit: ${JSON.stringify(limit)}`,
    )
  if (settledTurn.turn.error)
    failures.push(`a usage limit kept a diagnostic: ${settledTurn.turn.error}`)
  const after = await run.client.conversation.read(run.main.id)
  if (after.messages.some((each) => each.retried && each.userText === text))
    failures.push("a usage limit resumed the turn")
  await expectShown(run.page, "Usage limit reached", failures)
  await expectShown(run.page, "Reset time unknown", failures)
  const box = run.page.getByRole("checkbox", {
    name: "Auto-continue this project's threads when limits reset",
  })
  await box.check()
  if (
    !(await waitFor(async () => {
      const view = await run.client.conversation.read(run.main.id)
      return view.usageLimitAutoContinue === true
    }, 15_000))
  )
    failures.push("the gateway did not turn usage-limit continuation on")
  await box.uncheck()
  if (
    !(await waitFor(async () => {
      const view = await run.client.conversation.read(run.main.id)
      return view.usageLimitAutoContinue === false
    }, 15_000))
  )
    failures.push("the gateway did not turn usage-limit continuation off")
}
