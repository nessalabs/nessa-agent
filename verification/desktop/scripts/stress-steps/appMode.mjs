import { CannotRun } from "../lib/cli.mjs"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import {
  composerControls,
  css,
  keys,
  names,
  selectorFor,
  storage,
} from "../lib/selectors.mjs"
import { join } from "node:path"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { selectStressModel } from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { writeFileSync } from "node:fs"
import {
  composerSaysNothing,
  dock,
  expectShown,
  leaveTerminalSettings,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "appModes",
  default: 1,
  what: "Simple and Advanced switched in Settings › Advanced › Mode: Simple folds the model under the composer's +, a model picked there runs the next message, and Advanced's feature switch folds and unfolds it",
  after: 160,
  rank: 1,
  asks: "ask",
}

/**
 * App modes, switched where a person does: Settings › Advanced › Mode.
 * Simple hides Terminal from Settings and simplifies the composer: the
 * model, Fast and access are under +, whose Model opens the same picker
 * and whose Access checks the conversation's access; the model picked
 * there runs the next message, and focus is back on + once it closes.
 * Advanced again lists Terminal and the features, and turning "Simplified
 * composer" on folds the row there too, until it is turned off. The window
 * ends in Advanced with no picks, as it started, and what is stored says
 * so at each step.
 */
export default async function appModeStressStep(run, step, failures) {
  try {
    await appModeStep(run, step, failures)
  } finally {
    await restoreAdvanced(run.page, failures)
    // A model picked under + and never sent stays staged; the steps after
    // this one start from the conversation's model, so it is put back.
    if (run.appModeStaged) {
      const model = run.appModeStaged
      run.appModeStaged = undefined
      failures.push("the appMode step ended with a model picked under + and never sent")
      await selectStressModel(
        run.page,
        dock(run.page).locator(css.modelChip),
        model.displayName,
      ).catch(() => {})
    }
  }
}

/**
 * Puts the window back in Advanced with no picks, however the `appMode`
 * step ended, so the steps after it find the model chip in the row: closes
 * any menu or picker left open, leaves Settings, and announces the stored
 * settings as another window would.
 */
async function restoreAdvanced(page, failures) {
  // Escape only while something is open: in the workspace it means something
  // else. The picker's first Escape may only clear its search.
  const open = () => page.locator(`${css.modelPicker}, [role="menu"]`).count()
  for (let presses = 0; presses < 4 && (await open()); presses++) {
    await page.keyboard.press(keys.escape).catch(() => {})
    await waitFor(async () => (await open()) === 0, 1_000)
  }
  await leaveTerminalSettings(page).catch(() => {})
  await page
    .evaluate((key) => {
      localStorage.setItem(key, JSON.stringify({ mode: "advanced", picks: {} }))
      window.dispatchEvent(new StorageEvent("storage", { key }))
    }, storage.appMode)
    .catch(() => {})
  const back = await waitFor(
    async () =>
      (await page.locator(css.modelPicker).count()) === 0 &&
      (await dock(page).locator(`${css.modelChip}:visible`).count()) === 1,
    5_000,
  )
  if (!back) failures.push("after the appMode step the model chip is not back in the row")
}

/** Opens Settings › Advanced, which opens on its Mode tab. */
async function openModeSettings(page) {
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await page.locator(css.settingsCategory, { hasText: names.advanced }).click()
  await page.locator(css.settingsTab, { hasText: "Mode" }).click()
  await page.locator(selectorFor.settingRow("advanced-mode")).waitFor({ timeout: 10_000 })
}

async function appModeStep(run, step, failures) {
  const page = run.page
  const modeSwitch = page.locator(
    `${selectorFor.settingRow("advanced-mode")} [role="switch"]`,
  )
  const simplifiedFeature = page.locator(
    `${selectorFor.appFeature("simplified-composer")} [role="switch"]`,
  )
  const terminalFeature = page.locator(
    `${selectorFor.appFeature("terminal-settings")} [role="switch"]`,
  )
  const terminalListed = () =>
    page.locator(css.settingsCategory, { hasText: /^Terminal$/ }).count()
  const stored = () =>
    page.evaluate(
      (key) => JSON.parse(localStorage.getItem(key) ?? "null"),
      storage.appMode,
    )
  const storedIs = async (expected, when) => {
    const same = await waitFor(
      async () => JSON.stringify(await stored()) === JSON.stringify(expected),
      5_000,
    )
    if (!same)
      failures.push(
        `${when}, the window keeps ${JSON.stringify(await stored())}, not ${JSON.stringify(expected)}`,
      )
  }
  const chipShown = () => dock(page).locator(`${css.modelChip}:visible`).count()
  const more = () => dock(page).locator(css.composerMore)
  const shieldShown = () =>
    dock(page).locator(`${composerControls.access}:visible`).count()
  // The model and access are in the row (`true`) or folded under + (`false`).
  const rowShows = async (inRow, when) => {
    const settled = await waitFor(
      async () =>
        (await chipShown()) === (inRow ? 1 : 0) &&
        (await more().count()) === (inRow ? 0 : 1) &&
        (await shieldShown()) === (inRow ? 1 : 0) &&
        (await dock(page).locator(`${css.composerFast}:visible`).count()) ===
          (inRow ? 1 : 0),
      5_000,
    )
    if (!settled)
      failures.push(
        `${when}, the composer shows ${await chipShown()} model chip(s), ${await shieldShown()} shield(s) and ${await more().count()} +, not the model and access ${inRow ? "in its row" : "under +"}`,
      )
  }
  const shoot = (label) =>
    run.evidence
      ? page
          .screenshot({ path: join(run.evidence, `app-mode-${run.engine}-${label}.png`) })
          .catch(() => {})
      : Promise.resolve()

  // The run's window starts in Advanced (`lib/browser.mjs`).
  await openModeSettings(page)
  if ((await modeSwitch.getAttribute("aria-checked")) !== "true")
    failures.push("Advanced › Mode does not show the run's window in Advanced mode")
  if ((await terminalListed()) !== 1)
    failures.push("Advanced does not list Terminal in Settings")
  await modeSwitch.click()
  if (!(await waitFor(async () => (await simplifiedFeature.count()) === 0, 5_000)))
    failures.push("Simple still lists the features to choose")
  if (!(await waitFor(async () => (await terminalListed()) === 0, 5_000)))
    failures.push("Simple still lists Terminal in Settings")
  await storedIs({ mode: "simple", picks: {} }, "turned to Simple")
  await shoot("settings-simple")
  await leaveTerminalSettings(page)
  await rowShows(false, "in Simple")
  await shoot("composer-simple")

  // Under +, the same picker: the model picked there runs the next message.
  const before = await readWithReviews(run.client, run.main.id)
  const current = catalog.models.find((model) => model.modelId === before.runtime?.model)
  const target =
    current &&
    catalog.models.find(
      (model) => model.provider === current.provider && model.modelId !== current.modelId,
    )
  if (!target)
    throw new CannotRun("no second catalog model in this conversation's provider")
  // A model change from the switch to Ask before this step can still be
  // settling; Model is disabled only while it is in flight.
  await more().click()
  const modelItem = page.getByRole("menuitem", { name: /^Model/ })
  if (
    !(await modelItem.waitFor({ timeout: 5_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push("Simple's + offers no Model")
    return
  }
  const items = await page.getByRole("menuitem").allTextContents()
  if (
    !items[0]?.startsWith("Attach files") ||
    !items[1]?.startsWith("Model") ||
    !items[2]?.startsWith("Access")
  )
    failures.push(
      `Simple's + offers ${JSON.stringify(items)}, not Attach files, Model and Access`,
    )
  await shoot("more-menu")
  // Access, a submenu of +, checks what the conversation runs at: this step
  // runs from Ask (`stress-plan.mjs`).
  const accessItem = page.getByRole("menuitem", { name: /^Access/ })
  await accessItem.hover()
  await accessItem.press("ArrowRight").catch(() => {})
  const askItem = page.getByRole(...composerControls.accessItem.ask)
  const checked = await askItem.waitFor({ timeout: 5_000 }).then(
    () => askItem.getAttribute("aria-checked"),
    () => null,
  )
  if (checked !== "true")
    failures.push(
      `Access under + does not check Ask for approval (aria-checked ${checked}), the conversation's access`,
    )
  await shoot("more-access")
  // Back to +'s own items, with the submenu closed.
  await page.keyboard.press("ArrowLeft").catch(() => {})
  const enabled = await waitFor(
    async () => (await modelItem.getAttribute("aria-disabled")) !== "true",
    10_000,
  )
  if (!enabled) {
    failures.push("Model under + stayed disabled: a model change never settled")
    return
  }
  await modelItem.click()
  if (
    !(await page
      .locator(css.modelPicker)
      .waitFor({ timeout: 5_000 })
      .then(
        () => true,
        () => false,
      ))
  ) {
    failures.push("Model under + did not open the model picker")
    return
  }
  await page.locator(css.modelSearch).fill(target.displayName)
  await page
    .locator(css.modelOption)
    .filter({
      has: page
        .locator(css.modelOptionLabel)
        .getByText(target.displayName, { exact: true }),
    })
    .locator(css.modelOptionLabel)
    .click()
  // Staged until the next send; put back if the step ends before it.
  run.appModeStaged = current
  if (
    !(await waitFor(
      async () => (await page.locator(css.modelPicker).count()) === 0,
      5_000,
    ))
  )
    failures.push("picking a model under + left the picker open")
  if (
    !(await waitFor(
      () =>
        page.evaluate(
          (more) => document.activeElement?.matches(more) === true,
          css.composerMore,
        ),
      5_000,
    ))
  )
    failures.push("closing the picker opened from + did not hand focus back to +")
  const text = prompt(run, STRESS.model, step)
  const seen = await send(run, run.main.id, text, failures)
  run.appModeStaged = undefined
  const confirmed = await waitFor(async () => {
    const view = await readWithReviews(run.client, run.main.id)
    return view.runtime?.model === target.modelId && !view.modelChange ? view : null
  }, 15_000)
  if (!confirmed)
    failures.push(`a model picked under + did not run on ${target.displayName}`)
  await settled(run, run.main.id, seen, text, "completed", failures)
  await expectShown(page, `${SAYS.model}${target.modelId}`, failures)
  await composerSaysNothing(page, "in Simple", failures)

  // Advanced again: the features are listed, and Simplified composer folds the row.
  await openModeSettings(page)
  await modeSwitch.click()
  if (
    !(await simplifiedFeature.waitFor({ timeout: 5_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push("Advanced mode lists no Simplified composer")
    return
  }
  if ((await simplifiedFeature.getAttribute("aria-checked")) !== "false")
    failures.push("Advanced simplifies the composer before anyone turned it on")
  if ((await terminalFeature.getAttribute("aria-checked")) !== "true")
    failures.push("Advanced does not show Terminal settings until turned off")
  if (!(await waitFor(async () => (await terminalListed()) === 1, 5_000)))
    failures.push("Advanced again does not list Terminal in Settings")
  await simplifiedFeature.click()
  await storedIs(
    { mode: "advanced", picks: { "simplified-composer": true } },
    "with the composer simplified",
  )
  await shoot("settings-advanced-picked")
  await leaveTerminalSettings(page)
  await rowShows(false, "in Advanced with the composer simplified")
  await openModeSettings(page)
  await simplifiedFeature.click()
  await storedIs({ mode: "advanced", picks: {} }, "with the composer whole again")
  await leaveTerminalSettings(page)
  await rowShows(true, "back in Advanced")
  if (run.evidence)
    writeFileSync(
      join(run.evidence, `app-mode-${run.engine ?? "window"}-${step.index}.json`),
      JSON.stringify(
        {
          before: current.modelId,
          after: target.modelId,
          menu: items,
          confirmed: confirmed?.runtime,
        },
        null,
        2,
      ),
    )
}
