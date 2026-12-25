import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"

export const card = (page: Page, name: string) =>
  page.locator(`[data-library-card="${name}"]`)

export const tile = (page: Page, name: string) =>
  page.locator(`[data-library-own-folder="${name}"]`)

export const glow = (page: Page, name: string) =>
  tile(page, name)
    .locator(".glass-folder")
    .evaluate((folder) => getComputedStyle(folder).getPropertyValue("--folder-hue"))

export const nameField = (page: Page) => page.locator('[data-slot="folder-tile-field"]')

export const menuItem = (page: Page, name: string) =>
  page.getByRole("menuitem", { name, exact: true })

export async function openSampleLibrary(page: Page, origin: string, scene: string) {
  await page.goto(`${origin}/desktop.html?cloud=${scene}`)
  await page.locator(".library-entry").first().click()
  await page.getByRole("tab", { name: "Artifacts" }).click()
  await page.locator("[data-library-card]").first().waitFor()
}

export function tilesShown(page: Page): Promise<readonly string[]> {
  return page
    .locator("[data-library-own-folder]")
    .evaluateAll((all) =>
      all.map((each) => each.getAttribute("data-library-own-folder") ?? ""),
    )
}

export async function waitForFocus(
  page: Page,
  words: string,
  abort: AbortSignal,
  what: string,
) {
  await waitFor(
    () =>
      page.evaluate(() => {
        const active = document.activeElement
        return active?.getAttribute("aria-label") ?? active?.textContent ?? ""
      }),
    (name) => name.trim() === words,
    abort,
    what,
  )
}
