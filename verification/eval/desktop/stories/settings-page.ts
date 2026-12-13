import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = ".settings-tab"
const SETTINGS_HEADING = "#settings-heading"
const SETTINGS_MASTHEAD = ".settings-masthead"
const SETTINGS_PANEL = "#settings-panel"
const SETTINGS_ROW = '[data-slot="settings-row"]'
const SETTINGS_SCROLL = ".settings-scroll"
const SETTINGS_CONTENT = ".settings-content"
const SETTINGS_BAR_TITLE = ".settings-bar-title"
const SETTINGS_SEARCH = 'input[aria-label="Search settings"]'
const SETTINGS_FOUND = "[data-setting][data-found]"

const SIZES = [
  { width: 1440, height: 900 },
  { width: 1000, height: 700 },
  { width: 760, height: 700 },
  { width: 600, height: 700 },
] as const

const ABOVE_THE_FOLD = ["Appearance", "Workspace", "Privacy & Permissions"] as const

async function showCategory(
  page: Page,
  category: string,
  tab: string | undefined,
  abort: AbortSignal,
): Promise<void> {
  const folded = await page.evaluate(
    (sel) => document.querySelector(sel)?.getAttribute("data-sidebar") === "closed",
    SETTINGS,
  )
  if (folded) await page.keyboard.press("ControlOrMeta+KeyB")
  const cat = page.locator(SETTINGS_CATEGORY, { hasText: category }).first()
  await waitFor(
    () => cat.isVisible(),
    (visible) => visible,
    abort,
    `Settings category ${category} to be visible`,
  )
  await cat.click()
  if (folded) await page.keyboard.press("ControlOrMeta+KeyB")
  if (tab) {
    const tabButton = page.locator(SETTINGS_TAB, { hasText: tab }).first()
    await waitFor(
      () => tabButton.isVisible(),
      (visible) => visible,
      abort,
      `Settings tab ${tab} to be visible`,
    )
    await tabButton.click()
  }
  await waitFor(
    () =>
      page.evaluate(
        (headingSel) => document.querySelector(headingSel)?.textContent?.trim() ?? "",
        SETTINGS_HEADING,
      ),
    (text) => text === category,
    abort,
    `Settings heading to become ${category}`,
  )
}

async function readSafeCorner(
  page: Page,
): Promise<{ readonly safe: number; readonly bar: number }> {
  return page.evaluate((settingsSel) => {
    const surface = document.querySelector(settingsSel)
    if (!surface) return { safe: 0, bar: 0 }
    const px = (token: string) => {
      const probe = document.createElement("div")
      probe.style.cssText = `position:absolute;visibility:hidden;width:var(${token})`
      surface.append(probe)
      const width = probe.getBoundingClientRect().width
      probe.remove()
      return width
    }
    return {
      safe: px("--desktop-titlebar-safe-start"),
      bar: px("--desktop-titlebar-height"),
    }
  }, SETTINGS)
}

export default story(
  {
    rule: "SETPAGE-001",
    scenario: "settings-masthead-condense-arrival-search-hooks-studio-and-focus-ring",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1000, height: 700 })
    const studioButton = page
      .getByRole("button", { name: "nessa Studio Settings" })
      .first()
    await waitFor(
      () => studioButton.isVisible(),
      (visible) => visible,
      abort,
      "nessa Studio Settings footer button to be visible",
    )
    await studioButton.click()
    await waitFor(
      () => page.locator(SETTINGS).isVisible(),
      (visible) => visible,
      abort,
      "Settings to open from nessa Studio footer",
    )
    const settingsBox = await page.locator(SETTINGS).boundingBox()
    assert.ok(
      settingsBox && settingsBox.width >= 400 && settingsBox.height >= 400,
      `Settings should fill window: ${JSON.stringify(settingsBox)}`,
    )
    const backButton = page.getByRole("button", { name: "Back to nessa Studio" }).first()
    assert.equal(await backButton.isVisible(), true)
    await backButton.click()
    await waitFor(
      () => page.locator(SETTINGS).count(),
      (count) => count === 0,
      abort,
      "Back button to leave Settings",
    )

    await openSettings(page, abort, "Appearance")
    const categories = await page.evaluate(
      (sel) =>
        Array.from(document.querySelectorAll(sel)).map((item) =>
          (item.textContent ?? "").trim(),
        ),
      SETTINGS_CATEGORY,
    )
    assert.ok(categories.length >= 3, "Settings lists categories")

    for (const size of SIZES) {
      await page.setViewportSize(size)
      const { bar } = await readSafeCorner(page)
      for (const category of categories) {
        await showCategory(page, category, undefined, abort)
        const measured = await page.evaluate(
          ({ headingSel, panelSel, rowSel }) => {
            const title = document.querySelector(headingSel)?.getBoundingClientRect()
            const rows = Array.from(
              document.querySelectorAll(`${panelSel} ${rowSel}`),
            ).map((row) => Math.round(row.getBoundingClientRect().bottom))
            return {
              top: title ? Math.round(title.top) : -1,
              left: title ? Math.round(title.left) : -1,
              right: title ? Math.round(title.right) : -1,
              lastRow: rows.length > 0 ? Math.max(...rows) : null,
            }
          },
          {
            headingSel: SETTINGS_HEADING,
            panelSel: SETTINGS_PANEL,
            rowSel: SETTINGS_ROW,
          },
        )
        assert.ok(
          measured.top >= bar + 16,
          `${size.width}x${size.height} ${category}: title top ${measured.top} < bar+16 (${bar + 16})`,
        )
        assert.ok(
          measured.left >= 0 && measured.right <= size.width,
          `${size.width}x${size.height} ${category}: title within window`,
        )
        if (
          size.width === 1000 &&
          (ABOVE_THE_FOLD as readonly string[]).includes(category)
        ) {
          assert.notEqual(
            measured.lastRow,
            null,
            `1000x700 ${category}: expected settings rows to render`,
          )
          assert.ok(
            measured.lastRow !== null && measured.lastRow <= size.height,
            `1000x700 ${category}: last row ${measured.lastRow} below fold ${size.height}`,
          )
        }
      }
    }

    for (const size of [SIZES[1], SIZES[3]]) {
      await page.setViewportSize(size)
      await showCategory(page, "Workspace", "Keyboard", abort)
      const { safe } = await readSafeCorner(page)
      await page.evaluate(
        (sel) => document.querySelector(sel)?.scrollTo({ top: 0 }),
        SETTINGS_SCROLL,
      )
      await waitFor(
        () =>
          page.evaluate(
            (sel) => !document.querySelector(sel)?.hasAttribute("data-condensed"),
            SETTINGS_CONTENT,
          ),
        (uncondensed) => uncondensed,
        abort,
        `${size.width}x${size.height}: uncondensed at scroll top 0`,
      )
      await page.evaluate(
        (sel) => document.querySelector(sel)?.scrollTo({ top: 400 }),
        SETTINGS_SCROLL,
      )
      await waitFor(
        () =>
          page.evaluate(
            (sel) => Boolean(document.querySelector(sel)?.hasAttribute("data-condensed")),
            SETTINGS_CONTENT,
          ),
        (condensed) => condensed,
        abort,
        `${size.width}x${size.height}: condensed after scrolling`,
      )
      const after = await page.evaluate(
        ({ barTitleSel, settingsSel, headingSel }) => {
          const title = document.querySelector(barTitleSel)
          const box = title?.getBoundingClientRect()
          return {
            opacity: title ? Number(getComputedStyle(title).opacity) : 0,
            left: box ? Math.round(box.left) : -1,
            text: title?.textContent?.trim() ?? "",
            sidebar: document.querySelector(settingsSel)?.getAttribute("data-sidebar"),
            column: Math.round(
              document.querySelector(headingSel)?.getBoundingClientRect().left ?? -1,
            ),
          }
        },
        {
          barTitleSel: SETTINGS_BAR_TITLE,
          settingsSel: SETTINGS,
          headingSel: SETTINGS_HEADING,
        },
      )
      assert.equal(after.text, "Workspace")
      if (after.sidebar === "closed") {
        assert.ok(
          after.left >= safe,
          `${size.width}x${size.height}: condensed bar title left ${after.left} < safe ${safe}`,
        )
      } else {
        assert.ok(
          Math.abs(after.left - after.column) <= 1,
          `${size.width}x${size.height}: condensed bar title aligns with column`,
        )
      }
      await page.evaluate(
        (sel) => document.querySelector(sel)?.scrollTo({ top: 0 }),
        SETTINGS_SCROLL,
      )
      await waitFor(
        () =>
          page.evaluate(
            (sel) => !document.querySelector(sel)?.hasAttribute("data-condensed"),
            SETTINGS_CONTENT,
          ),
        (uncondensed) => uncondensed,
        abort,
        `${size.width}x${size.height}: uncondensed after scrolling back`,
      )
    }

    await page.setViewportSize({ width: 1000, height: 700 })
    await showCategory(page, "Appearance", undefined, abort)
    await page.locator(SETTINGS_CATEGORY, { hasText: "Workspace" }).first().click()
    const normalAnimations = await page.evaluate(
      ({ mastheadSel, panelSel }) =>
        [document.querySelector(mastheadSel), document.querySelector(panelSel)]
          .flatMap((el) => (el ? el.getAnimations() : []))
          .map((animation) => Number(animation.effect?.getTiming().duration ?? 0)),
      { mastheadSel: SETTINGS_MASTHEAD, panelSel: ".settings-panel" },
    )
    assert.ok(normalAnimations.length > 0, "arrival motion runs with motion allowed")
    for (const duration of normalAnimations) {
      assert.ok(duration <= 300, `arrival motion ${duration}ms must be <= 300ms`)
    }

    await showCategory(page, "Appearance", undefined, abort)
    const searchField = page.locator(SETTINGS_SEARCH).first()
    await searchField.fill("drifting light")
    await page.keyboard.press("Enter")
    await waitFor(
      () => page.locator(SETTINGS_FOUND).count(),
      (count) => count > 0,
      abort,
      "search result setting to be marked",
    )
    const landed = await page.evaluate(
      ({ scrollSel, headingSel, tabSel }) => {
        const row = document.querySelector('[data-setting="drifting-light"]')
        const scroller = document.querySelector(scrollSel)?.getBoundingClientRect()
        const box = row?.getBoundingClientRect()
        return {
          heading: document.querySelector(headingSel)?.textContent?.trim() ?? "",
          tab:
            document
              .querySelector(`${tabSel}[aria-selected="true"]`)
              ?.textContent?.trim() ?? "",
          inView: Boolean(
            box && scroller && box.top >= scroller.top && box.bottom <= scroller.bottom,
          ),
        }
      },
      { scrollSel: SETTINGS_SCROLL, headingSel: SETTINGS_HEADING, tabSel: SETTINGS_TAB },
    )
    assert.equal(landed.heading, "Appearance")
    assert.equal(landed.tab, "Motion")
    assert.equal(landed.inView, true)
    await waitFor(
      () => page.locator(SETTINGS_FOUND).count(),
      (count) => count === 0,
      abort,
      "search highlight mark to fade",
    )
    await page.locator(SETTINGS_HEADING).first().click()
    await page.keyboard.press("ControlOrMeta+KeyF")
    assert.equal(
      await page.evaluate(
        (sel) => document.activeElement?.matches(sel) ?? false,
        SETTINGS_SEARCH,
      ),
      true,
      "ControlOrMeta+F focuses Settings search",
    )
    await searchField.fill("")

    await showCategory(page, "Privacy & Permissions", "Access", abort)
    assert.equal(
      await page.locator('[data-setting="review-notices"]').count(),
      1,
      "review-notices row rendered",
    )
    assert.equal(
      await page.locator('[data-setting="remembered-rules"]').count(),
      1,
      "remembered-rules row rendered",
    )
    assert.equal(
      await page.locator('[data-setting$="-native-hooks"]').count(),
      0,
      "native hooks are not on Access tab",
    )

    await showCategory(page, "Privacy & Permissions", "Native hooks", abort)
    const hooksNote = await page.evaluate(
      (sel) => document.querySelector(sel)?.textContent ?? "",
      SETTINGS_PANEL,
    )
    assert.ok(
      hooksNote.includes(
        "Hooks can approve or change tool calls without asking. Turn them off for projects you don’t trust.",
      ),
      "Native hooks tab explains trust warning",
    )
    assert.ok(
      (await page.locator('[data-setting$="-native-hooks"]').count()) >= 2,
      "Claude and Codex native hook rows rendered",
    )

    await showCategory(page, "Appearance", "Theme", abort)
    await page.locator(SETTINGS_TAB, { hasText: "Theme" }).first().focus()
    await page.keyboard.press("ArrowRight")
    await waitFor(
      () => page.locator('[data-setting="tint-from-picture"]').count(),
      (count) => count > 0,
      abort,
      "ArrowRight to switch to Appearance > Header tab",
    )
    const tabRing = await page.evaluate((sel) => {
      const el = document.activeElement
      if (!el?.matches(sel)) return null
      const style = getComputedStyle(el)
      return { style: style.outlineStyle, width: Number.parseFloat(style.outlineWidth) }
    }, SETTINGS_TAB)
    assert.ok(
      tabRing && tabRing.style !== "none" && tabRing.width >= 1.5,
      `tab focus ring missing: ${JSON.stringify(tabRing)}`,
    )
    await page.keyboard.press("Tab")
    const switchRing = await page.evaluate(() => {
      const el = document.activeElement
      if (!el?.matches('[role="switch"]')) return null
      const style = getComputedStyle(el)
      return { style: style.outlineStyle, width: Number.parseFloat(style.outlineWidth) }
    })
    assert.ok(
      switchRing && switchRing.style !== "none" && switchRing.width >= 1.5,
      `switch focus ring missing: ${JSON.stringify(switchRing)}`,
    )

    await closeSettings(page, abort)

    const browser = page.context().browser()
    assert.ok(browser, "browser available for reduced-motion check")
    const reducedContext = await browser.newContext({
      viewport: { width: 1000, height: 700 },
      reducedMotion: "reduce",
    })
    const reducedErrors: string[] = []
    try {
      const reducedPage = await reducedContext.newPage()
      reducedPage.on("pageerror", (error) =>
        reducedErrors.push(`pageerror: ${error.message}`),
      )
      await reducedPage.goto(page.url())
      await waitFor(
        () => reducedPage.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "reduced-motion window to mount",
      )
      await openSettings(reducedPage, abort, "Appearance")
      await showCategory(reducedPage, "Appearance", undefined, abort)
      await reducedPage
        .locator(SETTINGS_CATEGORY, { hasText: "Workspace" })
        .first()
        .click()
      const stillAnimations = await reducedPage.evaluate(
        ({ mastheadSel, panelSel }) =>
          [document.querySelector(mastheadSel), document.querySelector(panelSel)].flatMap(
            (el) => (el ? el.getAnimations() : []),
          ).length,
        { mastheadSel: SETTINGS_MASTHEAD, panelSel: ".settings-panel" },
      )
      assert.equal(stillAnimations, 0, "no arrival animations under reduced motion")
      assert.deepEqual(reducedErrors, [])
    } finally {
      await reducedContext.close()
    }

    assert.deepEqual(windowHandle.errors(), [])
  },
)
