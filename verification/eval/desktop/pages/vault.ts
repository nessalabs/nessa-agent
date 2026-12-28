import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"

export const vaultStatus = (state: "unconfigured" | "locked" | "unlocked") => ({
  state,
  shortPassword: false,
  retryAfterSeconds: 0,
})

export const UNLOCK_DIALOG = '[data-vault-dialog="unlock"]'

export async function putOffLaunchUnlock(page: Page, abort: AbortSignal): Promise<void> {
  const dialog = page.locator(UNLOCK_DIALOG)
  await waitFor(
    () => dialog.count(),
    (count) => count === 1,
    abort,
    "the window to ask for the passphrase at launch while the vault is locked",
  )
  await dialog.getByRole("button", { name: "Later", exact: true }).click()
  await waitFor(
    () => dialog.count(),
    (count) => count === 0,
    abort,
    "the launch unlock dialog to close on Later",
  )
}
