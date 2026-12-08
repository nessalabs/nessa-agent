import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { RAISE_REVIEWS } from "../../../../scripts/mcp-test-server/scenarios/stress/turns.mjs"
import { composerControls } from "../lib/selectors.mjs"
import { raisedTurn } from "../lib/raise-evidence.mjs"
import { readFileSync } from "node:fs"
import {
  accessIs,
  card,
  dock,
  expectShown,
  pickAccess,
  prompt,
  send,
  settled,
  untilTurn,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "raises",
  default: 1,
  what: "times the shield raises the main chat from Ask to Full while its turn waits on a review: the agent takes Full mid-turn, the open review is allowed by the raise, and the turn asks nothing more",
  after: 100,
}

/**
 * raise: the shield raises the main chat from Ask to Full while its
 * turn waits on the first of three reviews: the gateway runs it
 * at Full while the turn still runs, the open review is allowed
 * by the raise with no click, and the turn asks nothing more
 */
export default async function raiseStep(run, step, failures) {
  if (!(await accessIs(run, run.main.id, step.from)))
    failures.push(`the raise does not start at ${step.from}`)
  const recordingBefore = readFileSync(run.stack.acpRecording, "utf8")
  const text = prompt(run, STRESS.raise, step)
  const seen = await send(run, run.main.id, text, failures)
  const first = `Raise 1 of ${RAISE_REVIEWS}`
  const asked = await untilTurn(
    run,
    run.main.id,
    { text },
    (_turn, current) => current.permissions.some((each) => each.title === first),
    30,
  )
  if (!asked.view?.permissions?.some((each) => each.title === first)) {
    failures.push("the raise turn did not ask its first review")
    return
  }
  if (!(await card(run.page)))
    failures.push("no card for the review open when access was raised")
  // Raised while the turn waits on that card, as a person does who meant
  // to give it full access and is asked anyway.
  await pickAccess(run.page, step.to)
  if (!(await accessIs(run, run.main.id, step.to)))
    failures.push(`the gateway did not run the chat at ${step.to} after the raise`)
  // The review open at the raise is allowed by it; none after it is asked,
  // so the turn ends with nobody clicking anything.
  const { turn, view } = await settled(
    run,
    run.main.id,
    seen,
    text,
    "completed",
    failures,
  )
  const said = (turn?.parts ?? []).map((part) => part.text ?? "").join("")
  for (let n = 1; n <= RAISE_REVIEWS; n += 1)
    if (!said.includes(`Raised ${n}.`))
      failures.push(
        `review ${n} of the raise turn was not allowed: ${JSON.stringify(said.slice(-120))}`,
      )
  if (!said.includes(SAYS.raised)) failures.push("the raise turn did not finish")
  // On the agent's wire: the mode change went while the turn waited on its
  // first review, that review was answered after it, and nothing more was
  // asked (the turn runs fast once allowed, so a read of the view cannot
  // tell this apart from a change held until the turn ended).
  const wire = raisedTurn(
    recordingBefore,
    readFileSync(run.stack.acpRecording, "utf8"),
    text,
  )
  if (!wire) failures.push("the raise turn's prompt is not in the agent's recording")
  else {
    if (!wire.modeChanged)
      failures.push(
        "the raise reached the agent only after its turn, not while it waited",
      )
    if (!wire.answeredAfterChange)
      failures.push("the review open at the raise was answered before the agent took it")
    if (wire.asked !== 1)
      failures.push(
        `the raised turn asked ${wire.asked} reviews, not only the one open at the raise`,
      )
  }
  if (view?.permissions?.length)
    failures.push(`${view.permissions.length} reviews still open after the raise`)
  if (await card(run.page, 1_000))
    failures.push("an approval card is still shown after the raise")
  await expectShown(run.page, SAYS.raised, failures)
  const shield = await dock(run.page)
    .locator(composerControls.access)
    .getAttribute("data-access-mode")
    .catch(() => null)
  if (shield !== composerControls.accessValue[step.to])
    failures.push(`the shield shows ${shield} after the raise, not ${step.to}`)
  run.mode = step.to
}
