import type { Page } from "playwright"

export const libraryCard = (page: Page, name: string) =>
  page.locator(`.library-home:not([hidden]) [data-library-card="${name}"]`)

export const openCard = (page: Page, name: string) =>
  libraryCard(page, name).locator(".library-card-open").click()

export const tabNames = (page: Page): Promise<readonly string[]> =>
  page
    .locator('.project-page[data-project="~library"] .project-tabs [role="tab"]')
    .allInnerTexts()
    .then((names) => names.map((name) => name.trim()))

export const frontName = (page: Page): Promise<string> =>
  page
    .locator(
      '.project-page[data-project="~library"] .project-tabs [role="tab"][aria-selected="true"]',
    )
    .innerText()
    .then((name) => name.trim())

export const chatBeside = (page: Page) =>
  page.getByRole("complementary", { name: "Chat", exact: true })

export async function openLibraryPlace(page: Page): Promise<void> {
  await page.locator(".issues-side").getByText("Library", { exact: true }).click()
  await page.locator(".library-home:not([hidden]) [data-library-page]").waitFor()
}
