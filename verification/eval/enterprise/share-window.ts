import type { Page } from "playwright"
import { waitFor } from "../src/wait.ts"

const UI_TIMEOUT_MS = 30_000

export const lookAgain = (page: Page) =>
  page.evaluate(() => window.dispatchEvent(new Event("focus")))

export async function clickSharedWithYou(
  page: Page,
  timeout = 5_000,
): Promise<string | null> {
  const landed = await page
    .locator(".shared-with-you-entry")
    .click({ timeout })
    .then(
      () => true,
      () => false,
    )
  if (landed) return null
  const dialog = page.locator('[data-slot="dialog"]').first()
  const text = (await dialog.isVisible()) ? await dialog.innerText().catch(() => "") : ""
  return text
    ? `a dialog covers Shared with you: ${JSON.stringify(text)}`
    : "Shared with you cannot be clicked"
}

export async function shareFromWindow(
  page: Page,
  conversationId: string,
  principalId: string,
  access: "read" | "comment" | "use",
  abort: AbortSignal,
  offered = `person:${principalId}`,
): Promise<void> {
  const row = page.locator(`[data-session-row="${conversationId}"]`).first()
  const dialog = page.locator(".shares-dialog")
  await waitFor(
    async () => {
      await row.click({ button: "right", timeout: 15_000 })
      await page
        .locator("[data-share-people]")
        .click({ timeout: 3_000 })
        .catch(() => page.keyboard.press("Escape"))
      return dialog.waitFor({ timeout: 2_000 }).then(
        () => true,
        () => false,
      )
    },
    (opened) => opened,
    AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
    "Share… dialog to open from conversation menu",
  )

  await dialog.locator("[data-share-find]").fill(principalId)
  const offer = dialog.locator(`[data-share-offer="${offered}"]`)
  await offer.waitFor({ timeout: 15_000 })
  await offer.dispatchEvent("mousedown")
  await dialog.locator("[data-share-access-field]").click()
  await page.locator(`[role="menuitemradio"][data-access="${access}"]`).click()
  await dialog.getByRole("button", { name: "Share", exact: true }).click()
  await dialog.waitFor({ state: "detached", timeout: 15_000 })
}
