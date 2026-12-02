import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { answerCard, expectShown, prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "waitingRows",
  default: 1,
  what: "reviews waiting under Needs you as a plain session row, no answers or form beside it; opened from the row and answered in the chat, the row leaves Needs you",
  shuffled: 300,
  asks: "notFull",
}

export default async function waitingRowStep(run, step, failures) {
  const text = prompt(run, STRESS.permission, step)
  const seen = await send(run, run.main.id, text, failures)
  // The conversation asks; the session list only lists it under Needs you.
  const group = run.page.locator('[data-list-group="needs-you"]')
  const row = group.locator(`[data-session-row="${run.main.id}"]`)
  const listed = await row
    .waitFor({ timeout: 30_000 })
    .then(() => true)
    .catch(() => false)
  if (!listed) {
    failures.push("the waiting conversation is not listed under Needs you")
    return
  }
  // A plain row: nothing of the request, no answers, no form beside it.
  const drawn = await group.evaluate((element) => ({
    role: element.getAttribute("role"),
    controls: [...element.querySelectorAll("button, input, textarea")]
      .filter((control) => !control.closest("[data-session-row]"))
      .map((control) => control.getAttribute("aria-label") ?? control.textContent),
    asks: element.querySelectorAll(".workspace-approval-command, .workspace-question")
      .length,
  }))
  if (drawn.role !== "listbox") failures.push(`Needs you is a ${drawn.role}`)
  if (drawn.controls.length || drawn.asks)
    failures.push(
      `Needs you draws the request beside its row: ${JSON.stringify(drawn.controls)}`,
    )
  // Opened from its row, the chat asks, and is answered there.
  await row.click()
  await answerCard(run, run.main.id, step.answer, failures, "Report the rows")
  await settled(run, run.main.id, seen, text, "completed", failures)
  await expectShown(
    run.page,
    step.answer === "allow" ? SAYS.allowed : SAYS.denied,
    failures,
  )
  if (!(await waitFor(async () => (await row.count()) === 0, 10_000)))
    failures.push("the answered row is still in Needs you")
}
