import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const PANE_HEADER = ".workspace-pane-header"
const MODEL_PICKER = '[data-slot="model-level-picker"]'
const MODEL_RAIL = '[data-slot="model-level-picker-rail-item"]'
const MODEL_OPTION = '[data-slot="model-level-picker-row"]'

type ComposerSnapshot = {
  readonly key: string | undefined
  readonly focused: boolean
  readonly running: boolean
  readonly empty: boolean
  readonly width: number
  readonly height: number
  readonly circle: boolean
  readonly typing: boolean
}

export default story(
  {
    rule: "COMPOSER-001",
    scenario: "composer-row-order-model-tiles-and-stacked-fold",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    await createChatInWindow(
      page,
      client,
      agent,
      "open chat for composer row check",
      "composer row ready",
      abort,
    )

    await advancedMode(page, abort)
    await closeSettings(page, abort)

    const dock = page.locator(`${FOCUSED_PANE} .workspace-dock`)
    const row = dock.locator(".desktop-composer-row")
    await row.waitFor()

    const modelChip = row.locator(".desktop-chip-model")
    await waitFor(
      () => modelChip.count(),
      (count) => count > 0,
      abort,
      "model chip to mount in composer row",
    )
    const model = await modelChip.evaluate((chip) => ({
      drawn:
        chip.querySelector('[data-slot="model-level-picker-trigger-label"]')
          ?.textContent ?? "",
      label: chip.getAttribute("aria-label") ?? "",
    }))
    assert.ok(
      model.drawn !== "" && !/^(Claude|OpenAI)\s/.test(model.drawn),
      `model chip draws short name without family prefix: ${JSON.stringify(model.drawn)}`,
    )
    assert.ok(
      model.label.includes(model.drawn),
      `model chip aria-label ${JSON.stringify(model.label)} holds ${JSON.stringify(model.drawn)}`,
    )
    assert.equal(
      await dock.locator('[aria-label^="Project"]').count(),
      0,
      "composer offers no project control",
    )

    const edges = await row.evaluate((element) => {
      const left = (selector: string) =>
        element.querySelector(selector)?.getBoundingClientRect().left ?? null
      return {
        model: left(".desktop-chip-model"),
        fast: left(".desktop-composer-fast"),
        access: left('[data-slot="composer-access-mode"]'),
        divider: left(".desktop-composer-divider"),
        send: left(".desktop-send"),
      }
    })
    const order = ["model", "fast", "access", "divider", "send"] as const
    for (const part of order) {
      assert.ok(edges[part] !== null, `composer row has ${part}`)
    }
    for (let at = 1; at < order.length; at += 1) {
      const prev = order[at - 1]
      const next = order[at]
      assert.ok(
        (edges[prev] as number) < (edges[next] as number),
        `composer row places ${prev} before ${next}: ${JSON.stringify(edges)}`,
      )
    }

    const under = await dock.evaluate((element) => {
      const card = element.querySelector("form.desktop-composer")
      return card?.nextElementSibling?.className ?? null
    })
    assert.equal(under, null, "nothing stands under the composer card")

    await modelChip.click()
    await page.locator(MODEL_PICKER).waitFor()
    await page.locator(`${MODEL_RAIL}[data-filter="all"]`).click()
    const tiles = page.locator(`${MODEL_OPTION} [data-slot="model-level-picker-mark"]`)
    await tiles.first().waitFor()
    const boxes = await tiles.evaluateAll((all) =>
      all.map((tile) => {
        const box = tile.getBoundingClientRect()
        const option = tile.closest('[role="option"]')?.getBoundingClientRect()
        return {
          width: Math.round(box.width * 10) / 10,
          height: Math.round(box.height * 10) / 10,
          fits:
            !!option &&
            box.top >= option.top - 0.5 &&
            box.bottom <= option.bottom + 0.5 &&
            box.left >= option.left - 0.5 &&
            box.right <= option.right + 0.5,
        }
      }),
    )
    assert.ok(boxes.length > 0, "all-models list renders provider tiles")
    for (const box of boxes) {
      assert.ok(
        Math.abs(box.width - box.height) <= 0.5 && box.width >= 12,
        `provider tile is square >= 12px: ${box.width}x${box.height}`,
      )
      assert.ok(box.fits, "provider tile fits inside its option row")
    }
    await page.keyboard.press("Escape")
    await waitFor(
      () => page.locator(MODEL_PICKER).count(),
      (count) => count === 0,
      abort,
      "Escape to close model picker",
    )

    const originalViewport = page.viewportSize()
    const beforeKeys = await page
      .locator(PANE)
      .evaluateAll((panes) => panes.map((pane) => (pane as HTMLElement).dataset.paneKey))
    const homeKey = await page
      .locator(FOCUSED_PANE)
      .evaluate((pane) => (pane as HTMLElement).dataset.paneKey ?? null)

    const composers = (): Promise<ComposerSnapshot[]> =>
      page.locator(PANE).evaluateAll((panes) =>
        panes.map((pane) => {
          const form = pane.querySelector(".desktop-composer")
          const wake = form?.querySelector(".desktop-composer-wake")
          const box = form?.getBoundingClientRect()
          return {
            key: (pane as HTMLElement).dataset.paneKey,
            focused: pane.hasAttribute("data-pane-focused"),
            running: form?.hasAttribute("data-running") ?? false,
            empty: form?.hasAttribute("data-empty") ?? false,
            width: Math.round(box?.width ?? 0),
            height: Math.round(box?.height ?? 0),
            circle: wake ? getComputedStyle(wake).display !== "none" : false,
            typing:
              !!form &&
              document.activeElement === form.querySelector("[data-composer-field]"),
          }
        }),
      )

    await page.setViewportSize({ width: 1200, height: 760 })
    try {
      await page.locator(`${FOCUSED_PANE} [data-composer-field]`).focus()
      for (let index = 0; index < 2; index += 1) {
        const count = await page.locator(PANE).count()
        await page.keyboard.press("ControlOrMeta+Shift+Backslash")
        await waitFor(
          () => page.locator(PANE).count(),
          (now) => now > count,
          abort,
          `vertical split ${index + 1} to add a pane`,
        )
      }

      const quiet = await waitFor(
        async () =>
          (await composers()).filter(
            (each) => !each.focused && each.empty && !each.running,
          ),
        (list) =>
          list.length > 0 &&
          list.every((each) => each.circle && each.width <= 40 && each.height <= 40),
        abort,
        "unfocused empty stacked panes to fold into circles",
      )
      assert.equal(
        (await composers()).some((each) => each.focused && each.circle),
        false,
        "focused pane keeps its composer unfolded",
      )

      const drafted = (await composers()).find((each) => each.focused)
      const other = quiet[0]
      assert.ok(drafted?.key && other?.key, "drafted and folded panes have keys")

      await page
        .locator(`[data-pane-key="${drafted.key}"] [data-composer-field]`)
        .fill("kept as a line")
      await page.locator(`[data-pane-key="${other.key}"] .desktop-composer-wake`).click()
      await waitFor(
        async () => (await composers()).find((each) => each.key === other.key),
        (now) => Boolean(now?.focused && now.typing && !now.circle),
        abort,
        "clicking folded circle to focus its pane and caret",
      )

      const kept = (await composers()).find((each) => each.key === drafted.key)
      assert.ok(
        kept && !kept.circle && kept.width > 40,
        `drafted pane stays unfolded: ${JSON.stringify(kept)}`,
      )
      await page
        .locator(`[data-pane-key="${drafted.key}"] [data-composer-field]`)
        .fill("")
    } finally {
      if (!abort.aborted) {
        const currentKeys = await page
          .locator(PANE)
          .evaluateAll((panes) =>
            panes.map((pane) => (pane as HTMLElement).dataset.paneKey),
          )
        const openedKeys = currentKeys.filter(
          (key): key is string => Boolean(key) && !beforeKeys.includes(key),
        )
        for (const key of openedKeys.reverse()) {
          await page.locator(`[data-pane-key="${key}"] ${PANE_HEADER}`).click()
          await page.keyboard.press("ControlOrMeta+KeyW")
          await waitFor(
            () => page.locator(`[data-pane-key="${key}"]`).count(),
            (count) => count === 0,
            abort,
            `ControlOrMeta+KeyW to close pane ${key}`,
          )
        }
        if (originalViewport) await page.setViewportSize(originalViewport)
        if (homeKey) {
          await page.locator(`[data-pane-key="${homeKey}"] ${PANE_HEADER}`).click()
          await waitFor(
            () =>
              page.evaluate(
                (selector) =>
                  (document.querySelector(selector) as HTMLElement | null)?.dataset
                    .paneKey ?? null,
                FOCUSED_PANE,
              ),
            (key) => key === homeKey,
            abort,
            "original pane to regain focus",
          )
        }
      }
    }

    assert.deepEqual(window.errors(), [])
  },
)
