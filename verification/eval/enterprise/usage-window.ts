import type { Page } from "playwright"
import {
  advancedMode,
  openSettings,
  openSettingsTab,
  settingsPanel,
  settingsTab,
} from "../src/index.ts"

export const usage = {
  tab: settingsTab,
  panel: settingsPanel,
  teamsList: ".settings-teams .teams-list",
  cap: "[data-usage-cap]",
  period: "[data-usage-window]",
  editor: "[data-usage-editor]",
  teamLimit: "[data-usage-cost-limit]",
}

export const METER = ':is([role="meter"], [role="progressbar"], meter, progress)'

const STEP_MS = 100
const SETTLE_MS = 15_000

export async function until<T>(
  page: Page,
  abort: AbortSignal,
  read: () => Promise<T | undefined>,
  what: string,
  waitMs = SETTLE_MS,
): Promise<T> {
  const limit = AbortSignal.any([abort, AbortSignal.timeout(waitMs)])
  let last: unknown
  while (!limit.aborted) {
    try {
      const value = await read()
      if (value !== undefined) return value
    } catch (error) {
      last = error
    }
    if (!limit.aborted) await page.waitForTimeout(STEP_MS).catch(() => {})
  }
  if (abort.aborted)
    throw new Error(`stopped waiting for ${what}: ${String(abort.reason)}`)
  throw new Error(
    `${what} within ${waitMs} ms${last === undefined ? "" : `: ${String(last)}`}`,
  )
}

export async function advanced(page: Page, abort: AbortSignal): Promise<void> {
  await advancedMode(page, abort)
}

export async function openTeams(page: Page, abort: AbortSignal): Promise<void> {
  await openSettings(page, abort, "Teams")
}

export async function openUsage(page: Page, abort: AbortSignal): Promise<void> {
  await openSettingsTab(page, abort, "Teams", "Usage & limits")
}
