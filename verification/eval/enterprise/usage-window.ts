import type { Page } from "playwright"
import { openSettingsTab } from "../src/index.ts"

export const usage = {
  teamsList: ".settings-teams .teams-list",
  cap: "[data-usage-cap]",
  period: "[data-usage-window]",
  editor: "[data-usage-editor]",
  teamLimit: "[data-usage-cost-limit]",
}

export const METER = ':is([role="meter"], [role="progressbar"], meter, progress)'

export async function openUsage(page: Page, abort: AbortSignal): Promise<void> {
  await openSettingsTab(page, abort, "Usage and limits", "Usage and limits")
}
