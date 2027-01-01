import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { pickAccessMode } from "../../turns/pages/chat.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const PANE_HEADER = ".workspace-pane-header"
const MODEL_PICKER = '[data-slot="model-level-picker"]'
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
    scenario: "one-line-that-grows-and-stacked-fold",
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
      Array(160).fill("The composer row is ready for a check.").join(" "),
      abort,
    )

    await advancedMode(page, abort)
    await closeSettings(page, abort)

    const dock = page.locator(`${FOCUSED_PANE} .workspace-dock`)
    const form = dock.locator("form.desktop-composer")
    const modelChip = dock.locator(".desktop-chip-model")
    await modelChip.waitFor()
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

    const boxes = () =>
      form.evaluate((element) => {
        const box = (selector: string) => {
          const found = element.querySelector(selector)?.getBoundingClientRect()
          return found ? { left: found.left, middle: found.top + found.height / 2 } : null
        }
        return {
          shape: (element as HTMLElement).dataset.shape,
          height: Math.round(element.getBoundingClientRect().height),
          more: box(".desktop-composer-more"),
          field: box("[data-composer-field]"),
          send: box(".desktop-send"),
        }
      })
    const leftToRight = (
      row: Awaited<ReturnType<typeof boxes>>,
      parts: readonly ("more" | "field" | "send")[],
    ) => {
      const placed = parts.map((part) => {
        const box = row[part]
        assert.ok(box, `composer has ${part}`)
        return box
      })
      for (const [at, box] of placed.entries())
        assert.ok(
          at === 0 ||
            ((placed[at - 1]?.left ?? 0) < box.left &&
              Math.abs((placed[at - 1]?.middle ?? 0) - box.middle) <= 1),
          `composer places ${parts.join(", ")} on one line: ${JSON.stringify(row)}`,
        )
    }
    const line = await boxes()
    assert.equal(line.shape, "line")
    leftToRight(line, ["more", "field", "send"])

    const under = await dock.locator(".desktop-composer-strip").evaluate((strip) => {
      const box = (selector: string) =>
        strip.querySelector(selector)?.getBoundingClientRect()
      const composer = strip.parentElement
        ?.querySelector("form.desktop-composer")
        ?.getBoundingClientRect()
      return {
        clear: strip.getBoundingClientRect().top - (composer?.bottom ?? Infinity),
        access: box(".desktop-composer-access")?.left ?? Infinity,
        model: box(".desktop-chip-model")?.left ?? -Infinity,
      }
    })
    assert.ok(
      under.clear >= 0 && under.access < under.model,
      `access and the model stand under the composer: ${JSON.stringify(under)}`,
    )

    const field = dock.locator("[data-composer-field]")
    await field.fill("A short note")
    assert.equal((await boxes()).shape, "line", "a short draft keeps the line")
    await field.fill("Words past the end of the line. ".repeat(12))
    const grown = await waitFor(
      boxes,
      (row) => row.shape === "rows",
      abort,
      "a long draft to take two rows",
    )
    leftToRight(grown, ["more", "send"])
    assert.ok(
      (grown.field?.middle ?? 0) < (grown.more?.middle ?? 0),
      "the draft stands over its controls",
    )
    await form.locator(".desktop-composer-more").click()
    const menu = page.locator('[role="menu"][data-state="open"]')
    await menu.waitFor()
    await waitFor(
      async () => {
        const over = await menu.boundingBox()
        const under = await form.boundingBox()
        return over && under ? under.y - (over.y + over.height) : 0
      },
      (gap) => gap >= 4 && gap <= 12,
      abort,
      "the + menu to open just above the composer, clear of the draft",
    )
    await page.keyboard.press("Escape")
    await menu.waitFor({ state: "detached" })
    await field.fill("")
    await waitFor(
      boxes,
      (row) => row.shape === "line" && row.height === line.height,
      abort,
      "an empty composer to go back to one line",
    )

    const view = page.viewportSize()
    await page.setViewportSize({ width: 1000, height: 420 })
    const fromEnd = () =>
      page
        .locator(`${FOCUSED_PANE} .workspace-transcript`)
        .evaluate((shown) =>
          Math.round(shown.scrollHeight - shown.clientHeight - shown.scrollTop),
        )
    const hidden = await page
      .locator(`${FOCUSED_PANE} .workspace-transcript`)
      .evaluate((shown) => shown.scrollHeight - shown.clientHeight)
    assert.ok(hidden > 200, `the chat is longer than its pane: ${hidden} px`)
    await waitFor(fromEnd, (gap) => gap <= 1, abort, "the chat to rest at its end")
    await field.click()
    await page.keyboard.type("One long paragraph without a break. ".repeat(14))
    await waitFor(
      boxes,
      (row) => row.shape === "rows" && row.height > line.height * 3,
      abort,
      "a long paragraph to grow the composer",
    )
    await waitFor(
      fromEnd,
      (gap) => gap <= 1,
      abort,
      "the chat to keep its end in sight while a paragraph is written",
    )
    await field.fill("")
    await waitFor(
      boxes,
      (row) => row.shape === "line",
      abort,
      "the emptied composer to go back to one line",
    )
    const narrowed = new Set<string | undefined>()
    for (const width of [1000, 760, 640, 560, 480, 420, 380]) {
      await page.setViewportSize({ width, height: 700 })
      const at = await waitFor(
        () =>
          form.evaluate((element) => ({
            shape: (element as HTMLElement).dataset.shape,
            field: element.querySelector("[data-composer-field]")?.clientWidth ?? 0,
          })),
        (now) => now.shape === "rows" || now.field >= 120,
        abort,
        `a usable field in a window ${width} px wide`,
      )
      narrowed.add(at.shape)
    }
    assert.deepEqual([...narrowed], ["line"], "the model leaves the line its room")
    if (view) await page.setViewportSize(view)

    await modelChip.click()
    await page.locator(MODEL_PICKER).waitFor()
    const tiles = page.locator(`${MODEL_OPTION} [data-slot="model-level-picker-mark"]`)
    await tiles.first().waitFor()
    const marks = await tiles.evaluateAll((all) =>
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
    for (const box of marks) {
      assert.ok(
        Math.abs(box.width - box.height) <= 0.5 && box.width >= 12,
        `provider mark is square >= 12px: ${box.width}x${box.height}`,
      )
      assert.ok(box.fits, "provider mark fits inside its option row")
    }
    await page.keyboard.press("Escape")
    await waitFor(
      () => page.locator(MODEL_PICKER).count(),
      (count) => count === 0,
      abort,
      "Escape to close model picker",
    )

    const seat = dock.locator(".desktop-composer-seat")
    await pickAccessMode(page, dock, "full", abort)
    await waitFor(
      () => seat.getAttribute("data-rising"),
      (rising) => rising === "",
      abort,
      "the shade to rise when full access is turned on",
    )
    await waitFor(
      () => seat.getAttribute("data-rising"),
      (rising) => rising === null,
      abort,
      "the shade to settle",
    )
    await waitFor(
      () =>
        seat.evaluate((element) =>
          ["::before", "::after"]
            .map((part) => getComputedStyle(element, part))
            .filter((part) => part.content !== "none" && part.content !== "normal")
            .every((part) => part.opacity === "0"),
        ),
      (gone) => gone,
      abort,
      "nothing red to stay under the composer while full access is on",
    )
    await pickAccessMode(page, dock, "ask", abort)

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
