import { css, keys } from "./selectors.mjs"

export async function openPlace(page, name) {
  const sidebar = await page.evaluate(
    (workspace) => document.querySelector(workspace)?.dataset.sidebar,
    css.workspace,
  )
  if (sidebar !== "open") await page.keyboard.press(keys.toggleSidebar)
  const mark = page.locator(css.sidebarViewToggle).first()
  if ((await mark.getAttribute("data-view")) !== "places") await mark.click()
  await page.locator(css.sidebarPlace, { hasText: name }).click()
  await page.locator(css.placeView).waitFor({ timeout: 5_000 })
}
