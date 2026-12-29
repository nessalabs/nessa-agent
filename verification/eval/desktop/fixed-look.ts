import assert from "node:assert/strict"
import { waitFor, type CheckContext } from "../src/index.ts"
import { commandKey } from "../src/command-key.ts"

const SAVED_BEFORE = {
  "nessa.desktop.theme": "ocean",
  "nessa.desktop.icon-family": "lucide",
}

export async function savedLookIsIgnored(
  engine: "chromium" | "webkit",
  { people, abort }: CheckContext,
): Promise<void> {
  const window = await people.owner.window(engine)
  const { page } = window
  await page.evaluate((saved) => {
    for (const [key, value] of Object.entries(saved)) localStorage.setItem(key, value)
  }, SAVED_BEFORE)

  for (const opening of ["first", "second"]) {
    await page.reload()
    await waitFor(
      () => page.evaluate(() => document.documentElement.dataset.desktopTheme),
      (theme) => theme !== undefined,
      abort,
      `the window to be drawn, ${opening} time`,
    )
    await page.keyboard.press(`${await commandKey(page)}+Comma`)
    await page
      .locator(".settings-nav-item:not(.settings-result)", { hasText: "Appearance" })
      .click()
    await page.locator('[data-setting="color-scheme"]').waitFor()
    const seen = await page.evaluate(() => {
      const every = (
        selector: string,
        attribute: string,
        within: ParentNode = document,
      ) =>
        Array.from(within.querySelectorAll(selector), (each) =>
          each.getAttribute(attribute),
        )
      const group = document.querySelector('[data-setting="color-scheme"]')?.parentElement
      return {
        themes: Array.from(new Set(every("[data-desktop-theme]", "data-desktop-theme"))),
        icons: Array.from(new Set(every(".settings-nav-item svg", "viewBox"))),
        firstGroup: group ? every("[data-setting]", "data-setting", group) : [],
        removed: every(
          '[data-setting="theme-colour"], [data-setting="icon-family"]',
          "data-setting",
        ),
      }
    })
    assert.deepEqual(seen, {
      themes: ["graphite"],
      icons: ["0 0 20 20"],
      firstGroup: ["color-scheme"],
      removed: [],
    })
  }
  assert.deepEqual(window.errors(), [])
}
