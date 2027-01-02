import assert from "node:assert/strict"
import { FIRST_PAGE_MS, startPreviewServer } from "../enterprise/preview-server.ts"
import type { CheckContext } from "../src/index.ts"
import { waitFor } from "../src/index.ts"
import { screens } from "./coherence-helpers/coherence-screens.mjs"
import { keys } from "./coherence-helpers/shared.mjs"
import { motionSettled } from "./pages/motion.ts"
import type { Engine } from "./sample-window.ts"

const STEP_MS = 30_000

export async function settingsWorkOverPopup(
  engine: Engine,
  { people, abort }: Pick<CheckContext, "people" | "abort">,
) {
  const screen = screens.find(({ name }) => name === "app-with-chats-companion-button")
  assert.ok(screen?.open, "the chat pop-up screen is listed")
  const preview = await startPreviewServer(abort)
  try {
    const window = await people.owner.window(engine)
    const browser = window.page.context().browser()
    assert.ok(browser, "browser handle available")
    const context = await browser.newContext({
      viewport: { width: 1280, height: 600 },
      reducedMotion: "no-preference",
    })
    try {
      const page = await context.newPage()
      page.setDefaultTimeout(STEP_MS)
      await page.goto(`${preview.url}${screen.page}`, { timeout: FIRST_PAGE_MS })
      await page.locator(screen.ready).first().waitFor()
      await screen.open(page)
      const popup = page.locator(".project-peek")
      const settings = page.locator(".settings")
      await popup.waitFor()

      await motionSettled(page, abort, "the pop-up to arrive")
      await page.evaluate(() => {
        const frames: number[] = []
        Object.assign(window, { settingsFrames: frames })
        const sample = () => {
          const shown = document.querySelector(".settings")
          if (shown) {
            let opacity = 1
            for (let each: Element | null = shown; each; each = each.parentElement)
              opacity *= Number(getComputedStyle(each).opacity)
            frames.push(opacity)
          }
          if (frames.length < 20) requestAnimationFrame(sample)
        }
        requestAnimationFrame(sample)
      })
      await page.keyboard.press(keys.settings)
      await settings.waitFor()
      const frames = await waitFor(
        () =>
          page.evaluate(
            () => (window as unknown as { settingsFrames: number[] }).settingsFrames,
          ),
        (all) => all.length >= 20,
        AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
        "twenty frames of Settings",
      )
      assert.deepEqual(
        frames.filter((opacity) => opacity < 1),
        [],
        "nothing behind Settings shows through on any frame",
      )
      await motionSettled(page, abort, "Settings to arrive")
      const command = (await page.evaluate(() => navigator.userAgent)).includes(
        "Macintosh",
      )
        ? "Meta"
        : "Control"
      await page.keyboard.press(`${command}+KeyF`)
      await page.keyboard.type("dark")
      assert.equal(
        await page.locator(".settings-search input").inputValue(),
        "dark",
        "the keyboard reaches Settings before anything in it is pressed",
      )
      await page.keyboard.press("Escape")
      const scroller = page.locator(".settings-scroll")
      const over = await scroller.boundingBox()
      assert.ok(over, "the Settings page is drawn")
      await page.mouse.move(over.x + over.width / 2, over.y + over.height / 2)
      await page.mouse.wheel(0, 150)
      await waitFor(
        () => scroller.evaluate((element) => element.scrollTop),
        (top) => top > 0,
        AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
        "Settings to scroll before anything in it is pressed",
      )
      await page.locator(".settings-content[data-condensed]").waitFor()

      const category = page.locator(".settings-nav-item", { hasText: "Workspace" })
      const at = await category.boundingBox()
      assert.ok(at, "the Workspace category is drawn")
      await page.mouse.click(at.x + at.width / 2, at.y + at.height / 2)
      await page.locator(".settings h1", { hasText: "Workspace" }).waitFor()
      assert.equal(await popup.count(), 1, "pressing in Settings leaves the pop-up open")

      await page.locator(".settings-nav-item", { hasText: "Plugins" }).click()
      const content = page.locator(".settings-content")
      await content.getByRole("button", { name: "Lab notes" }).first().click()
      await content.getByRole("button", { name: "Uninstall…" }).click()
      const inner = page.locator('.settings [data-slot="dialog"]')
      await inner.waitFor()
      assert.ok(
        await inner.locator('[data-slot="dialog-surface"]').evaluate((surface) => {
          const { backgroundColor, borderTopWidth } = getComputedStyle(surface)
          return backgroundColor !== "rgba(0, 0, 0, 0)" && borderTopWidth !== "0px"
        }),
        "a dialog opened in Settings keeps its own surface",
      )
      await page.keyboard.press("Escape")
      await inner.waitFor({ state: "detached" })
      assert.equal(await settings.count(), 1, "Escape closes only the inner dialog")
      assert.equal(await popup.count(), 1, "the pop-up outlives the inner dialog")

      await page.keyboard.press("Escape")
      await page.keyboard.press(keys.settings)
      await settings.waitFor({ state: "detached" })
      assert.equal(await popup.count(), 1, "the pop-up is still there after Settings")
      await waitFor(
        () => popup.evaluate((element) => element.contains(document.activeElement)),
        (within) => within,
        AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
        "the keyboard to be back in the pop-up",
      )

      await page.keyboard.press("Escape")
      await popup.waitFor({ state: "detached" })
    } finally {
      await context.close()
    }
  } finally {
    await preview.close()
  }
}
