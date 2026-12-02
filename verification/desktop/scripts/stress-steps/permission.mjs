import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { answerCard, expectShown, prompt, send, settled } from "../lib/stress-shared.mjs"

/**
 * permission: the agent asks; a card is answered in the window — or, under
 * full access, nothing is asked and the tool runs
 */
export default async function permissionStep(run, step, failures) {
  const text = prompt(run, STRESS.permission, step)
  const seen = await send(run, run.main.id, text, failures)
  if (step.mode === "full") {
    // Full access reaches the agent as its own mode: it asks for nothing.
    const { view } = await settled(run, run.main.id, seen, text, "completed", failures)
    if (view?.permissions?.length) failures.push("a review is open under full access")
    await expectShown(run.page, SAYS.allowed, failures)
    return
  }
  await answerCard(run, run.main.id, step.answer, failures, "Report the rows")
  await settled(run, run.main.id, seen, text, "completed", failures)
  await expectShown(
    run.page,
    step.answer === "allow" ? SAYS.allowed : SAYS.denied,
    failures,
  )
}
