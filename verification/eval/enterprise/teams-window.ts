import assert from "node:assert/strict"
import type { Page } from "playwright"
import { openSettings } from "../src/index.ts"

const escapeRegex = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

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
    .locator('[data-slot="dialog"]')
    .getByRole("button", { name: "Delete", exact: true })
    .click({ timeout: 10_000 })
}

export async function createTeamProjectInWindow(
  page: Page,
  projectName: string,
  teamName: string,
): Promise<void> {
  const head = page.locator(".workspace-sidebar .workspace-section-head").first()
  await head.hover({ timeout: 10_000 })
  await head.locator(".workspace-section-add").click({ timeout: 10_000 })
  const flow = page.locator(".new-channel")
  await page.locator('.new-channel-field[data-step="name"]').waitFor({ timeout: 10_000 })
  await page.locator('.new-channel-field[data-step="name"]').fill(projectName)
  await page.keyboard.press("Enter")
  await flow
    .locator('.new-channel-asked[data-step="name"]')
    .waitFor({ state: "detached", timeout: 10_000 })

  let ownerPicked = false
  for (let turn = 0; turn < 12; turn += 1) {
    const asked = flow.locator(".new-channel-asked[data-step]").first()
    if ((await asked.count()) === 0) {
      if (ownerPicked) break
      await flow
        .locator('.new-channel-asked[data-step="owner"]')
        .waitFor({ timeout: 10_000 })
    }
    const step = await asked.getAttribute("data-step")
    if (step === "owner") {
      await flow
        .getByRole("radio", { name: new RegExp(`^${escapeRegex(teamName)}`) })
        .click({ timeout: 10_000 })
      ownerPicked = true
    } else if (step === "folder") {
      await flow
        .getByRole("button", { name: "Make one for me" })
        .click({ timeout: 10_000 })
    } else if (step === "coordinator") {
      await flow.locator(".new-channel-placement").focus()
      await page.keyboard.press("Enter")
    } else if (step === "issues") {
      await flow.locator(".new-channel-placement:has([data-new-channel-issues])").focus()
      await page.keyboard.press("Enter")
    } else if (step === "model" || step === "notes") {
      await page.keyboard.press("Enter")
    } else if (step === "resources") {
      if (ownerPicked) break
      await page.keyboard.press("Enter")
    } else {
      break
    }
    if (step) {
      await flow
        .locator(`.new-channel-asked[data-step="${step}"]`)
        .waitFor({ state: "detached", timeout: 10_000 })
    }
  }

  assert.equal(ownerPicked, true, `New channel flow must ask for owner ${teamName}`)
  await flow.getByRole("button", { name: /^Create channel/ }).click({ timeout: 10_000 })
  await flow.waitFor({ state: "detached", timeout: 15_000 })
}
