import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { expectShown, prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "fails",
  default: 1,
  what: "turns that fail, each followed by another message",
  shuffled: 30,
  replyAfter: true,
}

/**
 * fail: the turn fails; the next message is sent in the same conversation
 */
export default async function failStep(run, step, failures) {
  const text = prompt(run, STRESS.fail, step)
  const seen = await send(run, run.main.id, text, failures)
  await settled(run, run.main.id, seen, text, "failed", failures)
  await expectShown(run.page, SAYS.beforeFailure, failures)
  const bubble = run.page.locator('[data-role="user"]', { hasText: text }).last()
  const row = bubble.locator("[data-message-failed]")
  const said = await row
    .waitFor({ timeout: 90_000 })
    .then(() => row.innerText())
    .catch(() => "")
  if (!/^Failed( after \d tries)?\s*·\s*Send again$/.test(said.trim()))
    failures.push(
      `the failed message reads "${said.trim()}" under it, not "Failed … · Send again"`,
    )
  if (said.includes(SAYS.failure))
    failures.push("the failure's diagnostic is drawn under the message")
  const below = await run.page
    .locator('[data-turn-terminal="failed"]', { hasText: SAYS.failure })
    .count()
  if (below > 0) failures.push("the failure is said again under the reply")
  const rows = await row.evaluateAll((nodes) =>
    nodes.map((node) => {
      const box = node.getBoundingClientRect()
      const button = node.querySelector("[data-turn-resend]")?.getBoundingClientRect()
      return button ? Math.abs(button.top - box.top) < box.height : false
    }),
  )
  if (rows[0] !== true) failures.push("Send again is not on the failed row")
}
