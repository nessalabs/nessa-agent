/**
 * Clicks Shared with you in `page`. Null once the click lands; otherwise what
 * stopped it, naming the dialog over the window when one is open.
 */
export async function clickSharedWithYou(page, timeout = 5_000) {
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
