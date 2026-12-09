import type { Page } from "playwright"
import { openSettings, waitFor } from "../src/index.ts"

export const teamsUi = {
  list: ".settings-teams .teams-list",
  title: ".settings-teams .teams-title",
  item: ".settings-teams .teams-item",
  refusal: ".settings-teams .teams-page > .teams-refusal",
}

export async function openTeams(page: Page, abort: AbortSignal): Promise<void> {
  await openSettings(page, abort, "Teams")
  await page.locator(teamsUi.list).waitFor({ timeout: 15_000 })
}

export async function selectTeam(page: Page, name: string): Promise<void> {
  await page.locator(teamsUi.list).getByText(name, { exact: true }).click({
    timeout: 15_000,
  })
  await page.locator(teamsUi.title, { hasText: name }).waitFor({ timeout: 10_000 })
}

export async function deleteSelectedTeam(page: Page): Promise<void> {
  await page.getByRole("button", { name: "Team actions" }).click({ timeout: 10_000 })
  await page.getByRole("menuitem", { name: "Delete team…" }).click({ timeout: 10_000 })
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Delete", exact: true })
    .click({ timeout: 10_000 })
}

export async function closeSettings(page: Page, abort: AbortSignal): Promise<void> {
  const back = page.getByRole("button", { name: "Back to nessa Studio" }).first()
  if (await back.isVisible()) await back.click()
  const panel = page.locator("#settings-panel")
  await waitFor(
    () => panel.count(),
    (count) => count === 0,
    AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
    "Settings to close",
  )
}
