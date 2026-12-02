import { CannotRun } from "../lib/cli.mjs"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { clearStarredModels } from "../lib/stress-conversation.mjs"
import { composerControls, css, keys } from "../lib/selectors.mjs"
import { join } from "node:path"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { writeFileSync } from "node:fs"
import {
  accessIs,
  composerSaysNothing,
  dock,
  expectShown,
  pickAccess,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "pickers",
  default: 1,
  what: "times a model is starred and then chosen with its thinking level by one press of a bar in the model picker, opened on Starred, and the next message runs on it",
  shuffled: 150,
  rank: 1,
}

/**
 * The model and thinking picker: a star lists a model under Starred, where
 * the picker then opens; one press of a bar stages that model at that
 * level, which the chip names, and keeps the picker open for another
 * level, while the model's name closes it; Fast beside the chip
 * is offered only for a model that has it; and the next message runs on
 * the model chosen. The star is taken off again: on Starred the row stays,
 * unstarred, until Starred is next shown.
 */
export default async function pickerStressStep(run, step, failures) {
  await clearStarredModels(run.page)
  try {
    await pickerStep(run, step, failures)
  } finally {
    await clearStarredModels(run.page).catch(() => {})
  }
}

/** The `picker` step's work, with the stars cleared around it by the step. */
async function pickerStep(run, step, failures) {
  const page = run.page
  const chip = dock(page).locator(css.modelChip)
  if (!(await waitFor(async () => !(await chip.isDisabled()), 10_000))) {
    failures.push("the established conversation's model chip is disabled")
    return
  }
  const before = await readWithReviews(run.client, run.main.id)
  const current = catalog.models.find((model) => model.modelId === before.runtime?.model)
  const bars = (model) =>
    (model.reasoning?.effortLevels ?? []).filter((level) => level !== "none")
  const target =
    current &&
    catalog.models.find(
      (model) =>
        model.provider === current.provider &&
        model.modelId !== current.modelId &&
        bars(model).length >= 2,
    )
  if (!target)
    throw new CannotRun(
      "no second catalog model with levels in this conversation's provider",
    )
  // The chat goes to Auto where its model offers it. A target not offered at
  // Auto on this platform (only Ask is verified for every model) takes the
  // chat to Ask in the same change, and the shield says so; one offered at
  // Auto keeps it.
  const { agents } = await run.client.agents.list()
  const offered = (modelId) =>
    agents
      .flatMap((agent) => agent.models)
      .find((model) => model.modelId === modelId)
      ?.approvalModes?.map((choice) => choice.id) ?? ["ask"]
  const startMode = offered(current.modelId).includes("auto") ? "auto" : "ask"
  if (before.approvalMode !== startMode) {
    await pickAccess(page, startMode)
    if (!(await accessIs(run, run.main.id, startMode))) {
      failures.push(`the chat did not come to ${startMode} before the model change`)
      return
    }
  }
  const endMode = offered(target.modelId).includes(startMode) ? startMode : "ask"
  const row = () =>
    page.locator(css.modelOption).filter({
      has: page
        .locator(css.modelOptionLabel)
        .getByText(target.displayName, { exact: true }),
    })
  const opened = () => page.locator(css.modelPicker).waitFor({ timeout: 5_000 })
  const closed = () =>
    page
      .locator(css.modelPicker)
      .waitFor({ state: "detached", timeout: 5_000 })
      .then(() => true)
      .catch(() => false)
  const star = async () => {
    const button = row().locator(css.modelStar)
    await row().hover()
    await button.click()
    if ((await button.getAttribute("aria-pressed")) !== "true")
      failures.push(`${target.displayName}'s star is not on once pressed`)
  }

  // A star, then the picker opens on Starred with the model listed once.
  await chip.click()
  await opened()
  await page.locator(css.modelSearch).fill(target.displayName)
  await star()
  await page.locator(css.modelSearch).fill("")
  await page.keyboard.press(keys.escape)
  if (!(await closed())) failures.push("Escape did not close the model picker")
  await chip.click()
  await opened()
  const onStarred = await page
    .locator(`${css.modelRail}[data-filter="starred"]`)
    .getAttribute("aria-current")
  if (onStarred !== "true")
    failures.push("with a star, the picker did not open on Starred")
  if ((await row().count()) !== 1)
    failures.push(`Starred does not list ${target.displayName} once`)
  if (run.evidence)
    await page
      .locator(css.modelPicker)
      .screenshot({ path: join(run.evidence, `picker-${run.engine}-starred.png`) })
      .catch(() => {})

  if ((await row().getAttribute("aria-disabled")) === "true")
    throw new CannotRun(`${target.displayName} cannot be chosen in this conversation`)
  // A sideways swipe over the row moves its level one step, and the picker
  // stays open. Fingers moving right (a negative deltaX) light one bar more.
  const lit = () => row().locator(`${css.modelBar}[data-lit]`).count()
  const total = await row().locator(css.modelBar).count()
  const litBefore = await lit()
  const up = litBefore < total
  await row().hover()
  // What the page received, for the failure message: each wheel's sideways
  // distance, unit, and time.
  await page.evaluate(() => {
    const seen = []
    window.__pickerWheels = seen
    window.addEventListener(
      "wheel",
      (event) =>
        seen.push([
          event.deltaX,
          event.deltaY,
          event.deltaMode,
          Math.round(event.timeStamp),
        ]),
      { capture: true, passive: true },
    )
  })
  // A swipe is a run of small moves less than 160 ms apart (the kit's
  // gesture gap); a pause longer than that starts a new swipe. Checking the
  // bars between moves takes longer than that, so one probe move learns how
  // far a move reaches in this engine, and after a pause that ends it, one
  // burst carries just past one step (44 px).
  const sign = up ? -1 : 1
  await page.mouse.wheel(sign * 16, 0)
  const reach = Math.abs(
    await page.evaluate(() => window.__pickerWheels.at(-1)?.[0] ?? 0),
  )
  await page.waitForTimeout(400)
  const moves = reach > 0 ? Math.floor(44 / reach) + 1 : 0
  await Promise.all(Array.from({ length: moves }, () => page.mouse.wheel(sign * 16, 0)))
  const litAfter = litBefore + (up ? 1 : -1)
  if (!(await waitFor(async () => (await lit()) === litAfter, 5_000)))
    failures.push(
      `a sideways swipe left ${await lit()} of ${target.displayName}'s bars lit, not ${litAfter} (wheels seen [dx, dy, mode, ms]: ${await page.evaluate(() => JSON.stringify(window.__pickerWheels))})`,
    )
  if ((await page.locator(css.modelPicker).count()) === 0)
    failures.push("a sideways swipe closed the model picker")

  // One press of a bar: that model at that level, and the picker stays open
  // so another level can be tried. A second bar moves the level again; the
  // model's name then closes the picker and keeps the level last pressed.
  const barLevel = async (bar) =>
    (await bar.getAttribute("aria-label"))?.split(", ").at(-1)
  const chipSays = (level) => `Change model, currently ${target.displayName}, ${level}`
  const chipBecomes = (label) =>
    waitFor(async () => (await chip.getAttribute("aria-label")) === label, 5_000)
  const tried = row().locator(css.modelBar).last()
  const triedLevel = await barLevel(tried)
  await tried.click()
  if (!(await chipBecomes(chipSays(triedLevel))))
    failures.push(
      `a bar at ${triedLevel} left the chip "${await chip.getAttribute("aria-label")}"`,
    )
  if ((await page.locator(css.modelPicker).count()) === 0)
    failures.push("a bar closed the model picker")
  if ((await row().getAttribute("aria-selected")) !== "true")
    failures.push(`after a bar, ${target.displayName}'s row is not the one chosen`)
  // The first bar, a level below the last (every model here has two or
  // more), so this check cannot pass on the first press alone. With every
  // bar lit it is a plain level, not the toggle that turns thinking off.
  const bar = row().locator(css.modelBar).first()
  const level = await barLevel(bar)
  await bar.click()
  const named = chipSays(level)
  if (!(await chipBecomes(named)))
    failures.push(
      `a second bar left the chip "${await chip.getAttribute("aria-label")}", not "${named}"`,
    )
  if ((await page.locator(css.modelPicker).count()) === 0)
    failures.push("a second bar closed the model picker")
  if (run.evidence)
    await page
      .locator(css.modelPicker)
      .screenshot({ path: join(run.evidence, `picker-${run.engine}-bar-kept-open.png`) })
      .catch(() => {})
  await row().locator(css.modelOptionLabel).click()
  if (!(await closed())) failures.push("the model's name left the model picker open")
  if (!(await chipBecomes(named)))
    failures.push(
      `the model's name left the chip "${await chip.getAttribute("aria-label")}", not "${named}"`,
    )
  const fast = dock(page).locator(css.composerFast)
  if ((await fast.isDisabled()) === target.fastMode)
    failures.push(
      `Fast is${target.fastMode ? " not" : ""} offered for ${target.displayName}`,
    )

  // The next message runs on it, and the chip still names that level.
  const text = prompt(run, STRESS.model, step)
  const seen = await send(run, run.main.id, text, failures)
  const confirmed = await waitFor(async () => {
    const view = await readWithReviews(run.client, run.main.id)
    return view.runtime?.model === target.modelId && !view.modelChange ? view : null
  }, 15_000)
  if (!confirmed) failures.push(`sending did not run on ${target.displayName}`)
  await settled(run, run.main.id, seen, text, "completed", failures)
  await expectShown(page, `${SAYS.model}${target.modelId}`, failures)
  const access = (await readWithReviews(run.client, run.main.id)).approvalMode
  if (access !== endMode)
    failures.push(
      `after the change to ${target.displayName} the chat runs at ${access}, not ${endMode}`,
    )
  const stepped =
    endMode !== startMode
      ? `Access is now Ask for approval. This model doesn’t offer ${startMode === "auto" ? "Auto approval" : "Full access"} here.`
      : undefined
  // The shield says it, as its tooltip; the composer has no line for it.
  const noticeText = () =>
    dock(page)
      .locator(composerControls.access)
      .getAttribute("data-tooltip")
      .then((text) => text ?? "")
      .catch(() => "")
  if (stepped && !(await waitFor(async () => (await noticeText()) === stepped, 10_000)))
    failures.push(`the shield did not say the chat moved to Ask: "${await noticeText()}"`)
  if (!stepped && (await noticeText()).includes("Access is now"))
    failures.push(
      `the shield says access moved though it was kept: "${await noticeText()}"`,
    )
  await composerSaysNothing(page, "after a model change", failures)
  if (
    (await dock(page)
      .locator(composerControls.access)
      .getAttribute("data-access-mode")) !== composerControls.accessValue[endMode]
  )
    failures.push(`the shield does not show ${endMode} after the model change`)
  if (run.evidence && stepped)
    await dock(page)
      .screenshot({ path: join(run.evidence, `picker-${run.engine}-stepped.png`) })
      .catch(() => {})
  if ((await chip.getAttribute("aria-label")) !== named)
    failures.push(
      `after the send the chip says "${await chip.getAttribute("aria-label")}"`,
    )

  // The star off again, so later runs open where the model is. On Starred
  // the model stays as its star comes off, shown unstarred, so a slip can be
  // undone there; it leaves the next time Starred is shown.
  await chip.click()
  await opened()
  const starButton = () => row().locator(css.modelStar)
  const starIs = async (pressed, when) => {
    if (
      !(await waitFor(
        async () => (await starButton().getAttribute("aria-pressed")) === pressed,
        5_000,
      ))
    )
      failures.push(
        `${when}, ${target.displayName}'s star is ${pressed === "true" ? "off" : "on"}`,
      )
  }
  await row().hover()
  await starButton().click()
  await starIs("false", "unstarred on Starred")
  if ((await row().count()) !== 1)
    failures.push(`unstarred, ${target.displayName} left Starred at once`)
  else if (!(await starButton().isVisible()))
    failures.push(`unstarred on Starred, ${target.displayName}'s hollow star is hidden`)
  const starredCount = await page
    .locator(`${css.modelRail}[data-filter="starred"]`)
    .textContent()
  if (!/\D0\s*$/.test(starredCount ?? ""))
    failures.push(`unstarred, Starred still counts "${starredCount}"`)
  if (run.evidence)
    await page
      .locator(css.modelPicker)
      .screenshot({ path: join(run.evidence, `picker-${run.engine}-unstarred-kept.png`) })
      .catch(() => {})
  // Starred again where it stayed, then off for good.
  await starButton().click()
  await starIs("true", "starred again on Starred")
  await starButton().click()
  await starIs("false", "unstarred a second time")
  await page.keyboard.press(keys.escape)
  if (!(await closed())) failures.push("Escape did not close the model picker")
  await chip.click()
  await opened()
  await page.locator(`${css.modelRail}[data-filter="starred"]`).click()
  if ((await row().count()) !== 0)
    failures.push(`reopened, Starred still lists ${target.displayName}`)
  await page.keyboard.press(keys.escape)
  if (!(await closed())) failures.push("Escape did not close the model picker")
  if (run.evidence)
    writeFileSync(
      join(run.evidence, `picker-${run.engine ?? "window"}-${step.index}.json`),
      JSON.stringify(
        {
          before: current.modelId,
          after: target.modelId,
          level,
          access: { before: startMode, after: endMode },
          confirmed: confirmed?.runtime,
        },
        null,
        2,
      ),
    )
}
