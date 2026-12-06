import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "spent",
  default: 1,
  what: "turns that fail for a passing reason on every try, still shown failed after the gateway stops resuming them",
  after: 45,
}

const TRIES = 4
const FAILED_ROW = /^Failed after 4 tries\s*·\s*Send again$/

const triesOf = async (run, seen, text) =>
  (await run.client.conversation.read(run.main.id)).messages.filter(
    (each) => !seen.has(each.executionId) && each.userText === text,
  )

const leftEnded = (run, from, executionId) =>
  run.stack.gateway
    .log()
    .slice(from)
    .split("\n")
    .some((line) => line.includes("is left ended") && line.includes(executionId))

async function shownFailed(run, text, failures, when) {
  const bubble = run.page.locator('[data-role="user"]', { hasText: text })
  const row = bubble.locator("[data-message-failed]")
  const said = await row
    .waitFor({ timeout: 30_000 })
    .then(() => row.innerText())
    .catch(() => "")
  if (!FAILED_ROW.test(said.trim()))
    failures.push(`${when}, the failed message reads ${JSON.stringify(said.trim())}`)
  const cancelled = await run.page
    .locator('[data-turn-terminal="cancelled"]')
    .filter({ hasText: "could not complete" })
    .count()
  if (cancelled > 0)
    failures.push(`${when}, the window shows the failed turn as cancelled`)
}

export default async function retrySpentStep(run, step, failures) {
  const text = prompt(run, STRESS.retrySpent, step)
  const logFrom = run.stack.gateway.log().length
  const seen = await send(run, run.main.id, text, failures)
  const spent = await waitFor(async () => {
    const tries = await triesOf(run, seen, text)
    return tries.length === TRIES &&
      tries.every((each) => each.status === "failed") &&
      !tries.some((each) => each.retryOwed)
      ? tries
      : undefined
  }, 120_000)
  if (!spent) {
    const tries = await triesOf(run, seen, text)
    failures.push(
      `the chain did not fail ${TRIES} times: ${JSON.stringify(tries.map((each) => each.status))}`,
    )
    return
  }
  await shownFailed(run, text, failures, "once the chain was spent")
  const last = spent.at(-1).executionId
  const declined = await waitFor(async () => leftEnded(run, logFrom, last), 180_000)
  if (!declined) {
    failures.push("the gateway never recorded that it stops resuming the spent chain")
    return
  }
  const after = await triesOf(run, seen, text)
  const statuses = after.map((each) => each.status)
  if (statuses.length !== TRIES || statuses.some((status) => status !== "failed"))
    failures.push(
      `after the gateway stopped resuming it, the chain reads ${JSON.stringify(statuses)}`,
    )
  if (after.some((each) => each.retryOwed))
    failures.push("a try is marked owed after the gateway stopped resuming the chain")
  await shownFailed(run, text, failures, "after the gateway stopped resuming it")
  if (run.evidence)
    await run.page
      .screenshot({
        path: join(run.evidence, `retry-spent-${run.engine}-r${step.index}.png`),
      })
      .catch((error) => log(`retry spent screenshot: ${error.message.split("\n")[0]}`))
}
