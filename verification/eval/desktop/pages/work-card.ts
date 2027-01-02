import type { Locator, Page } from "playwright"
import { waitFor } from "../../src/index.ts"

export const workCardIn = (container: Page | Locator): Locator =>
  container.getByRole("group", { name: "This chat’s work" })

export async function workCardOf(
  page: Page,
  project: string,
  chat: string,
): Promise<Locator> {
  await page.getByText(project, { exact: true }).first().click()
  await page.locator("[data-session-row]").filter({ hasText: chat }).first().click()
  const card = workCardIn(page)
  await card.waitFor()
  return card
}

export async function undoTheMerge(card: Locator): Promise<void> {
  await card.getByRole("button", { name: "Merged" }).click()
  await card.page().getByRole("menuitem", { name: "Undo merge" }).click()
}

export async function cardReads(
  card: Locator,
  words: string,
  abort: AbortSignal,
): Promise<void> {
  await waitFor(
    () => card.innerText(),
    (said) => said.includes(words),
    AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
    `the card to say ${JSON.stringify(words)}`,
  )
}
