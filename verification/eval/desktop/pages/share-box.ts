import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type PersonClient } from "../../src/index.ts"
import { walkThroughSignIn } from "../sign-in-answer.ts"

export const VAULT_PASSWORD = "eval-pages-vault-passphrase"

export async function signInToPages(
  client: PersonClient,
  abort: AbortSignal,
): Promise<void> {
  await client.calls.account.createVault({ passphrase: VAULT_PASSWORD })
  await signInAgain(client, abort)
}

export async function signInAgain(
  client: PersonClient,
  abort: AbortSignal,
): Promise<void> {
  const { signIn: started } = await client.calls.cloud.signIn()
  assert.ok(started?.url, "the gateway names where to sign in")
  await walkThroughSignIn(started.url, abort)
  await waitFor(
    () => client.calls.cloud.getStatus(),
    (status) => status.state === "connected",
    abort,
    "the gateway to be signed in to Nessa Cloud",
  )
}

export const shareBox = (page: Page) => page.locator(".publish-dialog")

export const pressInBox = (page: Page, name: string) =>
  shareBox(page).getByRole("button", { name, exact: true }).click()
