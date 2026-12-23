import type { Page } from "playwright"
import type { Capability, Person, Window } from "../../src/api.ts"
import { WITH_PROJECTS } from "../world.ts"

export const WITH_WINDOW: readonly Capability[] = [
  ...WITH_PROJECTS,
  "world.window.chromium",
]

export const WITH_HOST_WINDOW: readonly Capability[] = [
  ...WITH_WINDOW,
  "world.window.host",
]

export async function ownerWindow(
  people: Readonly<Record<string, Person>>,
  options?: { readonly host?: "desktop" },
): Promise<Window> {
  const owner = people.owner
  if (owner === undefined) throw new Error("the world has no person named owner")
  return owner.window("chromium", options)
}

export async function chooseLayout(
  page: Page,
  label: "Issues" | "Three columns",
): Promise<void> {
  if ((await page.$(".settings")) === null)
    await page.keyboard.press("ControlOrMeta+Comma")
  await page
    .locator(".settings-nav-item:not(.settings-result)", { hasText: "Workspace" })
    .click()
  await page.getByRole("button", { name: "Layout", exact: true }).click()
  await page.getByRole("menuitemradio", { name: label, exact: true }).click()
  await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
  await page.waitForSelector(".settings", { state: "detached", timeout: 10_000 })
}

export async function openTasks(page: Page): Promise<void> {
  await chooseLayout(page, "Issues")
  await page
    .locator(".issues-side [data-row]", { hasText: "Tasks" })
    .first()
    .click({ timeout: 15_000 })
  await page.locator(".issues-view[data-scope='all'][data-phase='live']").waitFor({
    timeout: 30_000,
  })
}

export async function openProjectTasks(page: Page): Promise<void> {
  await chooseLayout(page, "Issues")
  await page
    .locator(
      ".issues-side :is([aria-labelledby^='issues-side-projects'], [aria-label='Projects']) [data-row]:not([aria-label='Projects'])",
    )
    .first()
    .click({ timeout: 15_000 })
  await page.locator(".project-page").waitFor({ timeout: 10_000 })
  const tasks = page.locator(".project-page .issues-view[data-project]")
  if ((await tasks.count()) === 0) {
    await page.locator(".issues-add").first().click()
    await page
      .locator(".project-new-tab-tile", {
        has: page.locator(".project-new-tab-tile-label", { hasText: /^Tasks$/ }),
      })
      .click()
  }
  const back = page.locator(".project-page [aria-label='Back to the tasks']")
  if (await back.isVisible()) await back.click()
  await page
    .locator(".project-page .issues-view[data-project][data-phase='live']")
    .waitFor({ timeout: 30_000 })
}

export async function showBoard(page: Page): Promise<void> {
  await page.getByRole("tab", { name: /^All/ }).click()
  await page.getByRole("button", { name: "Board", exact: true }).click()
  await page.locator(".issues-board").waitFor({ timeout: 10_000 })
}

export const row = (page: Page, title: string) =>
  page.locator(".issues-list-row", { hasText: title }).first()

export const card = (page: Page, title: string) =>
  page.locator(".issue-card", { hasText: title }).first()

export async function cardColumn(page: Page, title: string): Promise<string | null> {
  return card(page, title).evaluate(
    (each) => each.closest("[data-status]")?.getAttribute("data-status") ?? null,
  )
}

export async function settledIn(
  page: Page,
  title: string,
  status: string,
  timeout = 15_000,
): Promise<void> {
  await page.waitForFunction(
    ({ title, status }) => {
      const found = Array.from(document.querySelectorAll(".issue-card")).find((each) =>
        each.textContent?.includes(title),
      )
      return (
        found?.closest("[data-status]")?.getAttribute("data-status") === status &&
        found.querySelector("[data-pending]") === null
      )
    },
    { title, status },
    { timeout },
  )
}
