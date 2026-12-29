import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"
import { commandKey } from "../../src/command-key.ts"

const SWITCHER_FIELD = '[role="dialog"] input'

export async function openFromSwitcher(page: Page, title: string, abort: AbortSignal) {
  await page.keyboard.press(`${await commandKey(page)}+k`)
  await waitFor(
    () => page.locator(SWITCHER_FIELD).isVisible(),
    (visible) => visible,
    abort,
    "the quick switcher to open",
  )
  await page.keyboard.type(title)
  await waitFor(
    () =>
      page
        .getByRole("option", { selected: true })
        .filter({ hasText: title, hasNotText: "new chat" })
        .count(),
    (count) => count === 1,
    abort,
    `${JSON.stringify(title)} to be the switcher's first answer`,
  )
  await page.keyboard.press("Enter")
}
