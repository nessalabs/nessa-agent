import type { Page } from "playwright"

export async function reloadSettled(page: Page): Promise<void> {
  await page.waitForLoadState("networkidle")
  await page.reload()
}
