import type { Page } from "playwright"
import { createNewProject } from "../desktop/pages/new-project.ts"
import { openSettings } from "../src/index.ts"

export const teamsUi = {
  list: ".settings-teams .teams-list",
  title: ".settings-teams .teams-title",
  item: ".settings-teams .teams-item",
  refusal: ".settings-teams .teams-page > .teams-refusal",
}

export async function openTeams(page: Page, abort: AbortSignal): Promise<void> {
  await openSettings(page, abort, "Groups")
  await page.locator(teamsUi.list).waitFor({ timeout: 15_000 })
}

export async function selectTeam(page: Page, name: string): Promise<void> {
  await page.locator(teamsUi.list).getByText(name, { exact: true }).click({
    timeout: 15_000,
  })
  await page.locator(teamsUi.title, { hasText: name }).waitFor({ timeout: 10_000 })
}

export async function deleteSelectedTeam(page: Page): Promise<void> {
  await page.getByRole("button", { name: "Group actions" }).click({ timeout: 10_000 })
  await page.getByRole("menuitem", { name: "Delete group…" }).click({ timeout: 10_000 })
  await page
    .locator('[data-slot="dialog"]')
    .getByRole("button", { name: "Delete group", exact: true })
    .click({ timeout: 10_000 })
}

export async function createTeamProjectInWindow(
  page: Page,
  projectName: string,
  teamName: string,
): Promise<void> {
  await createNewProject(page, { name: projectName, owner: teamName }, 15_000)
}
