import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { expectShown, prompt, send, shows } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "retries",
  default: 1,
  what: "turns whose first try fails for a passing reason and whose retry completes, shown as one message",
  shuffled: 40,
}

/**
 * retryRow: the first try fails for a passing reason; the window says it
 * is retrying above the message, the gateway's second try
 * completes, and the window shows the message once with
 * "Retried 1 time" and no failure
 */
export default async function retryRowStep(run, step, failures) {
  const text = prompt(run, STRESS.retryOnce, step)
  const seen = await send(run, run.main.id, text, failures)
  // The first try fails for a passing reason: the gateway says it will send
  // it again, and when, and the window says so above the message.
  let marked
  const owed = await waitFor(async () => {
    const view = await run.client.conversation.read(run.main.id)
    marked ??= view.messages.find(
      (each) => !seen.has(each.executionId) && each.userText === text && each.retryOwed,
    )
    return view.messages.find(
      (each) =>
        !seen.has(each.executionId) &&
        each.userText === text &&
        each.retryOwed &&
        each.retryAtMs !== undefined,
    )
  }, 30_000)
  if (!marked)
    failures.push("the passing failure was never marked as a retry the gateway owes")
  else if (!owed) failures.push("the owed retry never carried a due time")
  const bubble = run.page.locator('[data-role="user"]', { hasText: text })
  const caption = bubble.locator("[data-retry]")
  if (owed && !(await shows(run.page, "Retrying", 10_000)))
    failures.push("the window did not say it is retrying above the message")
  if (owed && run.evidence)
    await run.page
      .screenshot({
        path: join(run.evidence, `retry-waiting-${run.engine}-r${step.index}.png`),
      })
      .catch((error) => log(`retry screenshot: ${error.message.split("\n")[0]}`))
  // The gateway's second try completes: one chain, one row.
  const done = await waitFor(async () => {
    const view = await run.client.conversation.read(run.main.id)
    const tries = view.messages.filter(
      (each) => !seen.has(each.executionId) && each.userText === text,
    )
    return tries.length >= 2 && tries.at(-1).status === "completed" ? tries : undefined
  }, 90_000)
  if (!done) {
    failures.push("the gateway's retry of the passing failure did not complete")
    return
  }
  if (done.length !== 2) failures.push(`the turn took ${done.length} tries, not 2`)
  if (done[1].resumedFrom !== done[0].executionId)
    failures.push("the retry does not name the try it carries on")
  if (done.some((each) => each.retryOwed))
    failures.push("a retry is still marked owed once the chain completed")
  const recovered = await waitFor(
    async () =>
      (await caption.getAttribute("data-retry").catch(() => null)) === "recovered",
    30_000,
  )
  if (!recovered) failures.push("the caption over the message does not say it recovered")
  const said = (await caption.innerText().catch(() => "")).trim()
  if (said !== "Retried 1 time") failures.push(`the caption says ${JSON.stringify(said)}`)
  const copies = await bubble.locator(".workspace-bubble").count()
  if (copies !== 1) failures.push(`the window shows the message ${copies} times`)
  await expectShown(run.page, SAYS.recovered, failures)
  if (
    await run.page
      .locator('[data-turn-terminal="failed"]', { hasText: SAYS.overloaded })
      .count()
  )
    failures.push("the window shows the retried try's failure")
  // Pressed, the caption names the reason once.
  await caption.locator("button").click()
  const reasons = await bubble.locator("[data-retry-errors] li").allInnerTexts()
  if (reasons.length !== 1 || !reasons[0].includes("Provider overloaded"))
    failures.push(`the caption lists ${JSON.stringify(reasons)} as why`)
  if (run.evidence)
    await run.page
      .screenshot({
        path: join(run.evidence, `retry-recovered-${run.engine}-r${step.index}.png`),
      })
      .catch((error) => log(`retry screenshot: ${error.message.split("\n")[0]}`))
  await caption.locator("button").click()
}
