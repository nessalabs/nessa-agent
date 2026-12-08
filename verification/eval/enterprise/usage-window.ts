import type { Page } from "playwright"

const APP_MODE_KEY = "nessa.desktop.app-mode"

export const usage = {
  tab: '.settings-tabs [role="tab"]',
  category: ".settings-nav-item",
  teamsList: ".settings-teams .teams-list",
  cap: "[data-usage-cap]",
  period: "[data-usage-window]",
  total: "[data-usage-total]",
  editor: "[data-usage-editor]",
  teamLimit: "[data-usage-cost-limit]",
}

export const money = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  minimumFractionDigits: 2,
})

export async function advanced(page: Page): Promise<void> {
  await page.evaluate(([key, value]) => localStorage.setItem(key, value), [
    APP_MODE_KEY,
    JSON.stringify({ mode: "advanced", picks: {} }),
  ] as const)
  await page.reload({ waitUntil: "domcontentloaded" })
}

export async function openTeams(page: Page): Promise<void> {
  const category = page.locator(usage.category, { hasText: "Teams" })
  if (!(await category.isVisible())) await page.keyboard.press("ControlOrMeta+Comma")
  await category.click({ timeout: 15_000 })
}

export async function openUsage(page: Page): Promise<void> {
  await openTeams(page)
  await page.locator(usage.tab, { hasText: "Usage & limits" }).click({ timeout: 15_000 })
}

export async function until<T>(
  page: Page,
  read: () => Promise<T | undefined>,
  what: string,
  tries = 150,
): Promise<T> {
  let last: unknown
  for (let left = tries; left > 0; left -= 1) {
    try {
      const value = await read()
      if (value !== undefined) return value
    } catch (error) {
      last = error
    }
    await page.waitForTimeout(100)
  }
  throw new Error(
    `${what} after ${tries} reads${last === undefined ? "" : `: ${String(last)}`}`,
  )
}
