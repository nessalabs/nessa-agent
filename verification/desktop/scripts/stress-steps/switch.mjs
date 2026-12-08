import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { composerControls } from "../lib/selectors.mjs"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  accessIs,
  composerSaysNothing,
  dock,
  pickAccess,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"
import { stopShown } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "switches",
  default: 3,
  what: "access mode changes from the composer's shield",
  shuffled: 120,
}

/**
 * switch: the access shield picks another mode, sometimes mid-turn,
 * where the gateway takes it at once
 */
export default async function switchStep(run, step, failures) {
  if (step.during) {
    const text = prompt(run, STRESS.pause, step)
    const seen = await send(run, run.main.id, text, failures)
    if (!(await stopShown(run.page)))
      failures.push("Send did not turn into Stop while the turn ran")
    await pickAccess(run.page, step.to)
    // A change made mid-turn says nothing: the shield shows the choice at
    // once, the gateway takes it while the turn runs (the `raise` step
    // checks the turn's next call is decided at it), and the composer adds
    // no line about it.
    const chosen = await waitFor(
      async () =>
        (await dock(run.page)
          .locator(composerControls.access)
          .getAttribute("data-access-mode")
          .catch(() => null)) === composerControls.accessValue[step.to],
      5_000,
    )
    if (!chosen) failures.push("the shield did not show the choice while the turn ran")
    for (const _ of Array.from({ length: 6 })) {
      await composerSaysNothing(run.page, "of the mid-turn access change", failures)
      await run.page.waitForTimeout(250)
    }
    if (run.evidence && !run.accessHintShot) {
      run.accessHintShot = true
      await dock(run.page)
        .locator(".desktop-composer")
        .screenshot({ path: join(run.evidence, `access-held-${run.engine}.png`) })
        .catch(() => {})
    }
    await settled(run, run.main.id, seen, text, "completed", failures)
  } else {
    await pickAccess(run.page, step.to)
  }
  if (!(await accessIs(run, run.main.id, step.to)))
    failures.push(`the gateway does not run the conversation at ${step.to}`)
  const shield = await dock(run.page)
    .locator(composerControls.access)
    .getAttribute("data-access-mode")
    .catch(() => null)
  if (shield !== composerControls.accessValue[step.to])
    failures.push(
      `the shield shows ${shield}, not ${composerControls.accessValue[step.to]}`,
    )
  run.mode = step.to
}
