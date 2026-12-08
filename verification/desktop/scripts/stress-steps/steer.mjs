import { STRESS, SAYS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { composerControls } from "../lib/selectors.mjs"
import {
  dock,
  expectShown,
  pageText,
  prompt,
  send,
  settled,
  shows,
} from "../lib/stress-shared.mjs"
import { stopShown } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "steers",
  default: 1,
  what: "messages typed into a running turn, then Stop: on Claude and Codex the turn reads the message, nothing of it runs after Stop, no turn the agent started itself is shown, and the next message is answered",
  after: 372,
}

/** The agents whose adapter takes a message into the running turn. */
const STEERS = new Set(["claude", "codex"])

/**
 * steer: a message typed while the agent works joins that turn
 * (MIDTURN-002, design/features/agents/mid-turn-input.md). The scripted
 * agent says `Steered: <text>` in the running turn when it takes one, and
 * Claude's says `After Stop: <text>` at the start of its next prompt when it
 * still holds one after a cancel, as Claude Code does. Stop must end
 * everything sent into the turn (MIDTURN-004), so that line never shows,
 * and the next message gets its own answer (MIDTURN-006).
 */
export default async function steerStep(run, step, failures) {
  const text = prompt(run, STRESS.wait, step, " steered")
  const seen = await send(run, run.main.id, text, failures)
  await expectShown(run.page, SAYS.waiting, failures)
  if (!(await stopShown(run.page))) {
    failures.push("Send did not turn into Stop while the turn ran")
    return
  }
  const steer = prompt(run, STRESS.steer, step)
  const box = dock(run.page).locator("textarea")
  await box.fill(steer)
  await box.press("Enter")
  const steers = STEERS.has(run.stack.agent)
  if (steers && !(await shows(run.page, `Steered: ${steer}`)))
    failures.push(`the running turn did not read ${JSON.stringify(steer)}`)
  await dock(run.page)
    .getByRole(...composerControls.stop)
    .click({ timeout: 10_000 })
  await settled(run, run.main.id, seen, text, "cancelled", failures)
  const next = prompt(run, STRESS.reply, step, " after steer")
  const before = await send(run, run.main.id, next, failures)
  await settled(run, run.main.id, before, next, "completed", failures)
  await expectShown(run.page, `${SAYS.echo}${next}`, failures)
  if ((await pageText(run.page)).includes("After Stop:"))
    failures.push(`a message sent into a stopped turn ran after Stop: ${steer}`)
  if ((await pageText(run.page)).includes("Detached:"))
    failures.push(`a turn the agent started on its own was shown: ${steer}`)
  if (!steers && !(await shows(run.page, steer)))
    failures.push(`${JSON.stringify(steer)} typed mid-turn is not shown`)
}
