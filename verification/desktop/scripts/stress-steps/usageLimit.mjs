import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  ANTIGRAVITY_RESET_AFTER_MS,
  ANTIGRAVITY_TIER,
} from "../../../../scripts/mcp-test-server/scripted-frames.mjs"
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
 * preference is turned on and back off, and the turn is not resumed. Under
 * Antigravity the limit is timed and its row names the plan with Upgrade.
 */
export default async function usageLimitStep(run, step, failures) {
  const text = prompt(run, STRESS.limit, step)
  const seen = await send(run, run.main.id, text, failures)
  const settledTurn = await settled(run, run.main.id, seen, text, "failed", failures)
  if (!settledTurn.turn) return
  const limit = settledTurn.turn.usageLimit
  const timed = run.stack.agent === "antigravity"
  if (!limit || limit.provider !== run.stack.agent)
    failures.push(
      `the turn is not a ${run.stack.agent} usage limit: ${JSON.stringify(limit)}`,
    )
  else if (timed) antigravityLimit(limit, failures)
  else if (limit.recovery !== "unknown")
    failures.push(
      `the turn is not an unknown ${run.stack.agent} usage limit: ${JSON.stringify(limit)}`,
    )
  if (settledTurn.turn.error)
    failures.push(`a usage limit kept a diagnostic: ${settledTurn.turn.error}`)
  const after = await run.client.conversation.read(run.main.id)
  if (after.messages.some((each) => each.retried && each.userText === text))
    failures.push("a usage limit resumed the turn")
  await expectShown(run.page, "Usage limit reached", failures)
  if (timed) {
    await expectShown(run.page, ANTIGRAVITY_TIER.name, failures)
    const upgrade = run.page.locator("[data-usage-limit-upgrade]").last()
    if (
      (await upgrade.getAttribute("href").catch(() => null)) !==
      ANTIGRAVITY_TIER.upgradeUri
    )
      failures.push("the limit row offers no Upgrade link to the plan's page")
  } else await expectShown(run.page, "Reset time unknown", failures)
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

/**
 * AGENT-021: agy's five-hour text, timed by the usage read the gateway ran
 * after it (the scripted Gemini window refreshes two hours on), and the plan
 * `session/new` named.
 */
function antigravityLimit(limit, failures) {
  const ahead = (limit.resetsAtMs ?? 0) - Date.now()
  if (
    limit.recovery !== "timed_reset" ||
    ahead <= 0 ||
    ahead > ANTIGRAVITY_RESET_AFTER_MS
  )
    failures.push(`agy's limit is not timed by its usage read: ${JSON.stringify(limit)}`)
  if (
    limit.planName !== ANTIGRAVITY_TIER.name ||
    limit.upgradeUrl !== ANTIGRAVITY_TIER.upgradeUri
  )
    failures.push(`agy's limit does not name its plan: ${JSON.stringify(limit)}`)
}
