import type { Page } from "playwright"

export const usage = {
  tab: '.settings-tabs [role="tab"]',
  category: ".settings-nav-item",
  panel: "#settings-panel",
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

const STEP_MS = 100
const SETTLE_MS = 15_000

function stopped(abort: AbortSignal, what: string): void {
  if (abort.aborted) throw new Error(`stopped waiting for ${what}`)
}

export async function until<T>(
  page: Page,
  abort: AbortSignal,
  read: () => Promise<T | undefined>,
  what: string,
  waitMs = SETTLE_MS,
): Promise<T> {
  let last: unknown
  for (let waited = 0; waited <= waitMs; waited += STEP_MS) {
    stopped(abort, what)
    try {
      const value = await read()
      if (value !== undefined) return value
    } catch (error) {
      last = error
    }
    await page.waitForTimeout(STEP_MS)
  }
  throw new Error(
    `${what} within ${waitMs} ms of waiting${last === undefined ? "" : `: ${String(last)}`}`,
  )
}

async function openCategory(page: Page, abort: AbortSignal, name: string): Promise<void> {
  const category = page.locator(usage.category, { hasText: name })
  await until(
    page,
    abort,
    async () => {
      if (await category.isVisible()) return true
      await page.keyboard.press("ControlOrMeta+Comma")
      await category.waitFor({ timeout: 1_000 })
      return true
    },
    `Settings to open on ${name}`,
  )
  await category.click({ timeout: SETTLE_MS })
}

export async function advanced(page: Page, abort: AbortSignal): Promise<void> {
  await openCategory(page, abort, "Advanced")
  await page.locator(usage.tab, { hasText: "Mode" }).click({ timeout: SETTLE_MS })
  const toggle = page.locator(usage.panel).getByRole("switch", { name: "Advanced mode" })
  if (!(await toggle.isChecked({ timeout: SETTLE_MS }))) await toggle.click()
  await until(
    page,
    abort,
    async () => ((await toggle.isChecked()) ? true : undefined),
    "Advanced mode to turn on",
  )
}

export async function openTeams(page: Page, abort: AbortSignal): Promise<void> {
  await openCategory(page, abort, "Teams")
}

export async function openUsage(page: Page, abort: AbortSignal): Promise<void> {
  await openTeams(page, abort)
  await page
    .locator(usage.tab, { hasText: "Usage & limits" })
    .click({ timeout: SETTLE_MS })
}
