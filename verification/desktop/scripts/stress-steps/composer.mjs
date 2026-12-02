import { css, keys } from "../lib/selectors.mjs"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "composers",
  default: 1,
  what: "times the composer's row is read: the model is named without its family, Fast stands beside it, access before the hairline and Send, no project is offered, nothing stands under the card, the model picker's provider tiles are square, and in three short stacked panes an empty composer you are not in folds to a circle that opens it",
  shuffled: 550,
}

/**
 * composer: the composer's row names the model short, with thinking,
 * the hairline and Send at its end; the model menu's provider
 * tiles are square; stacked three high in a short window, a
 * pane you are not in with nothing typed folds its composer to
 * a circle, one with a draft keeps its line, and pressing a
 * circle puts the caret in that pane's field
 */
/**
 * The composer's row: attach, the model's short name with its thinking
 * level, and Fast at its start; at its end the access choice, a hairline,
 * then what acts. No project is offered there, and nothing stands under
 * the card.
 */
export default async function composerStep(run, step, failures) {
  await run.exclusive(async () => {
    const page = run.page
    const dock = page.locator(css.focusedPane).locator(".workspace-dock")
    const row = dock.locator(".desktop-composer-row")
    await row.waitFor({ timeout: 10_000 })
    // The chip draws the model's short name; its whole name stays its label.
    const model = await row.locator(".desktop-chip-model").evaluate((chip) => ({
      drawn:
        chip.querySelector('[data-slot="model-level-picker-trigger-label"]')
          ?.textContent ?? "",
      label: chip.getAttribute("aria-label") ?? "",
    }))
    if (model.drawn === "" || /^(Claude|OpenAI)\s/.test(model.drawn))
      failures.push(`the model chip draws ${JSON.stringify(model.drawn)}`)
    if (!model.label.includes(model.drawn))
      failures.push(
        `the model chip draws ${JSON.stringify(model.drawn)}, which its name ${JSON.stringify(model.label)} does not hold`,
      )
    if ((await dock.locator('[aria-label^="Project"]').count()) > 0)
      failures.push("the composer still offers a project")
    // Left to right: the model, Fast beside it, then at the row's end
    // access, the hairline, Send.
    const edges = await row.evaluate((element) => {
      const left = (selector) =>
        element.querySelector(selector)?.getBoundingClientRect().left ?? null
      return {
        model: left(".desktop-chip-model"),
        fast: left(".desktop-composer-fast"),
        access: left('[data-slot="composer-access-mode"]'),
        divider: left(".desktop-composer-divider"),
        send: left(".desktop-send"),
      }
    })
    const order = ["model", "fast", "access", "divider", "send"]
    if (
      order.some((part) => edges[part] === null) ||
      order.some((part, at) => at > 0 && edges[order[at - 1]] >= edges[part])
    )
      failures.push(
        `the row is not model, Fast, access, hairline, Send: ${JSON.stringify(edges)}`,
      )
    // Nothing under the card: the dock ends with the composer.
    const under = await dock.evaluate((element) => {
      const card = element.querySelector("form.desktop-composer")
      return card?.nextElementSibling?.className ?? null
    })
    if (under !== null)
      failures.push(`something stands under the composer: ${JSON.stringify(under)}`)
    if (run.evidence)
      await dock.screenshot({
        path: join(run.evidence, `composer-${run.engine}.png`),
      })
    if (await modelTilesSquare(run, row, failures))
      await stackedComposersFold(run, failures)
  })
}

/**
 * The model menu's rows lead with their provider's tile as a square: the
 * row's icon slot is narrower than the tile, which once squeezed it into a
 * tall sliver. Resolves whether the menu closed again.
 */
async function modelTilesSquare(run, row, failures) {
  const page = run.page
  await row.locator(".desktop-chip-model").click({ timeout: 10_000 })
  await page.locator(css.modelPicker).waitFor({ timeout: 5_000 })
  // Every model, not only the provider the picker opens on.
  await page.locator(`${css.modelRail}[data-filter="all"]`).click()
  const tiles = page.locator(`${css.modelOption} [data-slot="model-level-picker-mark"]`)
  await tiles.first().waitFor({ timeout: 5_000 })
  const boxes = await tiles.evaluateAll((all) =>
    all.map((tile) => {
      const box = tile.getBoundingClientRect()
      const row = tile.closest('[role="option"]')?.getBoundingClientRect()
      return {
        width: Math.round(box.width * 10) / 10,
        height: Math.round(box.height * 10) / 10,
        fits:
          !!row &&
          box.top >= row.top - 0.5 &&
          box.bottom <= row.bottom + 0.5 &&
          box.left >= row.left - 0.5 &&
          box.right <= row.right + 0.5,
      }
    }),
  )
  for (const box of boxes)
    if (Math.abs(box.width - box.height) > 0.5 || box.width < 12)
      failures.push(
        `a model row's provider tile is ${box.width}x${box.height}px, not a square of 12px or more`,
      )
    else if (!box.fits) failures.push("a model row's provider tile spills out of its row")
  if (run.evidence)
    await page
      .locator(css.modelPicker)
      .screenshot({ path: join(run.evidence, `composer-${run.engine}-models.png`) })
      .catch(() => {})
  await page.keyboard.press(keys.escape)
  const closed = await page
    .locator(css.modelPicker)
    .waitFor({ state: "detached", timeout: 5_000 })
    .then(() => true)
    .catch(() => false)
  if (!closed) failures.push("Escape did not close the model picker")
  return closed
}

/**
 * Three panes stacked in a short window: a pane you are not in with nothing
 * typed shows its composer as a circle alone, one left with a draft keeps
 * its line, and pressing a circle focuses its pane with the caret in the
 * field. The panes it opens are closed again and the window size restored.
 */
async function stackedComposersFold(run, failures) {
  const page = run.page
  const size = page.viewportSize()
  const before = await page
    .locator(css.pane)
    .evaluateAll((panes) => panes.map((pane) => pane.dataset.paneKey))
  const home = await page.locator(css.focusedPane).getAttribute("data-pane-key")
  const composers = () =>
    page.locator(css.pane).evaluateAll((panes) =>
      panes.map((pane) => {
        const form = pane.querySelector(".desktop-composer")
        const wake = form?.querySelector(".desktop-composer-wake")
        const box = form?.getBoundingClientRect()
        return {
          key: pane.dataset.paneKey,
          focused: pane.hasAttribute("data-pane-focused"),
          running: form?.hasAttribute("data-running") ?? false,
          empty: form?.hasAttribute("data-empty") ?? false,
          width: Math.round(box?.width ?? 0),
          height: Math.round(box?.height ?? 0),
          circle: wake ? getComputedStyle(wake).display !== "none" : false,
          typing: !!form && document.activeElement === form.querySelector("textarea"),
        }
      }),
    )
  await page.setViewportSize({ width: 1200, height: 760 })
  try {
    await page.locator(css.focusedPane).locator("textarea").focus()
    for (let i = 0; i < 2; i += 1) {
      const count = await page.locator(css.pane).count()
      await page.keyboard.press(keys.splitDown)
      if (
        !(await waitFor(
          async () => (await page.locator(css.pane).count()) > count,
          5_000,
        ))
      ) {
        failures.push(`⇧⌘\\ left ${count} panes, not ${count + 1}`)
        return
      }
    }
    // The new panes are empty sessions; the first one opened is now a pane you are not in.
    const folded = async () =>
      (await composers()).filter((c) => !c.focused && c.empty && !c.running)
    const circles = await waitFor(async () => {
      const quiet = await folded()
      return (
        quiet.length > 0 &&
        quiet.every((c) => c.circle && c.width <= 40 && c.height <= 40)
      )
    }, 5_000)
    const quiet = await folded()
    if (quiet.length === 0) failures.push("no empty pane you are not in to fold")
    else if (!circles)
      failures.push(
        `an empty pane you are not in did not fold to a circle: ${JSON.stringify(quiet)}`,
      )
    if ((await composers()).some((c) => c.focused && c.circle))
      failures.push("the pane you are in shows its composer as a circle")
    if (run.evidence)
      await page.screenshot({
        path: join(run.evidence, `composer-${run.engine}-stacked.png`),
      })
    // A draft keeps its line when its pane is left.
    const drafted = (await composers()).find((c) => c.focused)
    const other = quiet[0]
    if (drafted && other) {
      await page
        .locator(`[data-pane-key="${drafted.key}"] textarea`)
        .fill("kept as a line")
      await page
        .locator(`[data-pane-key="${other.key}"] .desktop-composer-wake`)
        .click({ timeout: 5_000 })
      const pressed = await waitFor(async () => {
        const now = (await composers()).find((c) => c.key === other.key)
        return now?.focused && now.typing && !now.circle
      }, 5_000)
      if (!pressed)
        failures.push(
          `pressing pane ${other.key}'s circle left it ${JSON.stringify((await composers()).find((c) => c.key === other.key))}`,
        )
      const kept = (await composers()).find((c) => c.key === drafted.key)
      if (!kept || kept.circle || kept.width <= 40)
        failures.push(`a pane left with a draft folded: ${JSON.stringify(kept)}`)
      await page.locator(`[data-pane-key="${drafted.key}"] textarea`).fill("")
    }
  } finally {
    // Close what this opened, newest first, and give the window back its size.
    const opened = (
      await page
        .locator(css.pane)
        .evaluateAll((panes) => panes.map((pane) => pane.dataset.paneKey))
    ).filter((key) => !before.includes(key))
    for (const key of opened.reverse()) {
      await page.locator(`[data-pane-key="${key}"] ${css.paneHeader}`).click()
      await page.keyboard.press(keys.closePane)
      if (
        !(await waitFor(
          async () => (await page.locator(`[data-pane-key="${key}"]`).count()) === 0,
          5_000,
        ))
      )
        failures.push(`⌘W did not close pane ${key} the step opened`)
    }
    if (size) await page.setViewportSize(size)
    // Back in the pane the step started in, as later steps expect.
    if (
      home &&
      (await page.locator(css.focusedPane).getAttribute("data-pane-key")) !== home
    ) {
      await page.locator(`[data-pane-key="${home}"] ${css.paneHeader}`).click()
      const back = await waitFor(
        async () =>
          (await page.locator(css.focusedPane).getAttribute("data-pane-key")) === home,
        5_000,
      )
      if (!back) failures.push(`pane ${home} was not focused again after the step`)
    }
  }
}
