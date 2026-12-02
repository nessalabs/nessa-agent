import { CannotRun } from "../lib/cli.mjs"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { composerControls, css } from "../lib/selectors.mjs"
import { join } from "node:path"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { writeFileSync } from "node:fs"
import {
  answerCard,
  card,
  dock,
  expectShown,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "modelSwitches",
  default: 1,
  what: "same-provider model choices through the actual composer picker, applied by the next send",
  shuffled: 140,
  rank: 1,
  asks: "ask",
}

export default async function modelStep(run, step, failures) {
  const picker = dock(run.page).locator(css.modelChip)
  // A mode switch just before this step can still be settling. The picker
  // is disabled only while that change is in flight.
  const enabled = await waitFor(async () => !(await picker.isDisabled()), 10_000)
  if (!enabled) {
    failures.push("the established conversation's model picker is disabled")
    return
  }
  const before = await readWithReviews(run.client, run.main.id)
  const current = catalog.models.find((model) => model.modelId === before.runtime?.model)
  const target =
    current &&
    catalog.models.find(
      (model) => model.provider === current.provider && model.modelId !== current.modelId,
    )
  if (!target)
    throw new CannotRun("no second catalog model in this conversation's provider")
  const text = prompt(run, STRESS.permission, step)
  const seen = await send(run, run.main.id, text, failures)
  if (!(await card(run.page))) {
    failures.push("no original review before model change")
    return
  }
  const waiting = await readWithReviews(run.client, run.main.id)
  const original = waiting.permissions.map((review) => ({
    review: review.review,
    executionId: review.executionId,
    options: review.options,
  }))
  const draft = prompt(run, STRESS.model, step)
  const box = dock(run.page).locator("textarea")
  await box.fill(draft)
  await picker.click()
  const photograph = run.evidence && !run.modelPhotographed
  if (photograph)
    await run.page.screenshot({
      path: join(run.evidence, `model-${run.engine}-picker.png`),
      scale: "css",
    })
  await run.page.locator(css.modelSearch).fill(target.displayName)
  await run.page
    .locator(css.modelOption)
    .filter({
      has: run.page
        .locator(css.modelOptionLabel)
        .getByText(target.displayName, { exact: true }),
    })
    .locator(css.modelOptionLabel)
    .click()
  // Picking only stages the model: the picker shows it, and the gateway is
  // asked for nothing until the next message is sent.
  if (
    !(await waitFor(
      async () => (await picker.getAttribute("aria-label"))?.includes(target.displayName),
      5_000,
    ))
  )
    failures.push("the picker did not show the staged model")
  const asked = await waitFor(async () => {
    const view = await readWithReviews(run.client, run.main.id)
    return view.runtime?.model !== current.modelId || view.modelChange ? view : null
  }, 2_000)
  if (asked) {
    failures.push("picking a model changed the conversation before a message was sent")
    return
  }
  const staged = await readWithReviews(run.client, run.main.id)
  if (photograph) {
    await run.page.screenshot({
      path: join(run.evidence, `model-${run.engine}-staged-review-draft.png`),
      scale: "css",
    })
    run.modelPhotographed = true
  }
  const unchanged = staged.permissions.map((review) => ({
    review: review.review,
    executionId: review.executionId,
    options: review.options,
  }))
  if (JSON.stringify(original) !== JSON.stringify(unchanged))
    failures.push("model change replaced the original review or its choices")
  if ((await box.inputValue()) !== draft)
    failures.push("model change lost the unsent draft")
  if (
    !(await dock(run.page)
      .getByRole(...composerControls.stop)
      .count())
  )
    failures.push("model change removed Stop while its original turn waits")
  await answerCard(run, run.main.id, "allow", failures, "Report the rows")
  await settled(run, run.main.id, seen, text, "completed", failures)
  if ((await box.inputValue()) !== draft)
    failures.push("answering the original review lost the model-change draft")
  // Sending applies the staged model first, and the message runs on it.
  const next = await send(run, run.main.id, draft, failures)
  const confirmed = await waitFor(async () => {
    const view = await readWithReviews(run.client, run.main.id)
    return view.runtime?.model === target.modelId && !view.modelChange ? view : null
  }, 15_000)
  if (!confirmed) {
    failures.push("sending did not apply the staged model")
    return
  }
  await settled(run, run.main.id, next, draft, "completed", failures)
  await expectShown(run.page, `${SAYS.model}${target.modelId}`, failures)
  if (run.evidence)
    writeFileSync(
      join(run.evidence, `model-${run.engine ?? "window"}-${step.index}.json`),
      JSON.stringify(
        {
          before: current.modelId,
          after: target.modelId,
          original,
          confirmed: confirmed.runtime,
          effect: confirmed.modelChangeEffect,
        },
        null,
        2,
      ),
    )
}
