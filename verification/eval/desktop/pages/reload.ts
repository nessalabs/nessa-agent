import type { Page } from "playwright"

const QUIET_MS = 2_000
const LOOK_MS = 100

export async function reloadSettled(page: Page): Promise<void> {
  await page.waitForLoadState("networkidle")
  await page.reload()
}

export async function loadedWhole(page: Page): Promise<void> {
  let quietMs = 0
  const heard = () => {
    quietMs = 0
  }
  page.on("request", heard).on("requestfinished", heard).on("requestfailed", heard)
  while (quietMs < QUIET_MS) {
    quietMs += LOOK_MS
    await page.waitForTimeout(LOOK_MS)
  }
  page.off("request", heard).off("requestfinished", heard).off("requestfailed", heard)
}
