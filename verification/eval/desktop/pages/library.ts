import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"

const CARD = "[data-library-card]"

export async function openLibrary(page: Page): Promise<void> {
  const issues = page.locator(".issues-side").getByText("Library", { exact: true })
  const row = (await issues.count()) > 0 ? issues : page.locator(".library-entry")
  await row.first().click()
  await page.locator("[data-library-page]").waitFor()
}

export async function cardsShown(page: Page): Promise<readonly string[]> {
  return page
    .locator(CARD)
    .evaluateAll((all) => all.map((card) => card.getAttribute("data-library-card") ?? ""))
}

export async function waitForCards(
  page: Page,
  expected: readonly string[],
  abort: AbortSignal,
  what: string,
): Promise<readonly string[]> {
  return waitFor(
    () => cardsShown(page),
    (names) =>
      names.length === expected.length &&
      names.every((name, at) => name === expected[at]),
    abort,
    what,
  )
}

export async function openFilter(
  page: Page,
  filter: "type" | "from" | "app" | "where",
): Promise<void> {
  await page.locator("[data-library-filters]").click()
  await page.locator(`[data-library-filter="${filter}"]`).click()
}

export async function chooseFilter(
  page: Page,
  filter: "type" | "from" | "app" | "where",
  label: string,
) {
  await openFilter(page, filter)
  await page.getByRole("menuitemradio", { name: label, exact: true }).press("Enter")
  await page.getByRole("menu").first().waitFor({ state: "detached" })
}

export async function searchLibrary(page: Page, words: string) {
  await page.locator("[data-library-page] .library-search input").first().fill(words)
}

export async function typeChoices(page: Page): Promise<readonly string[]> {
  await openFilter(page, "type")
  const items = page.getByRole("menuitemradio")
  await items.first().waitFor()
  const texts = await items.allInnerTexts()
  await page.keyboard.press("Escape")
  await items.first().waitFor({ state: "detached" })
  return texts.map((text) => text.trim())
}

export async function waitForTypeChoices(
  page: Page,
  expected: readonly string[],
  abort: AbortSignal,
  what: string,
): Promise<readonly string[]> {
  return waitFor(
    () => typeChoices(page),
    (choices) =>
      choices.length === expected.length &&
      choices.every((choice, at) => choice === expected[at]),
    abort,
    what,
  )
}
