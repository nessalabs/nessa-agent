import { VAULT_PASSPHRASE, changeVaultPassphrase, unlockVault } from "../lib/vault.mjs"
import { openAccounts } from "../lib/settings-pages.mjs"
import { closeSettings } from "../lib/stress-shared.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "passphrases",
  default: 1,
  what: "vault passphrase changes through Settings, each sealed and explicitly unlocked, followed by a conversation reply",
  shuffled: 610,
}

export default async function passphraseStep(run, step, failures) {
  await run.exclusive(async () => {
    const needsUnlock = (await run.client.vault.status()).state === "locked"
    await openAccounts(run.page)
    if (needsUnlock) await run.page.locator('[data-vault-dialog="unlock"]').waitFor()
    await unlockVault(run.page, { expectedContainer: "[data-settings-layers]" })
    const locked = async () => (await run.client.vault.status()).state === "locked"
    await changeVaultPassphrase(
      run.page,
      `disposable cobalt orchard vault stress passphrase ${step.index}`,
      { locked },
    )
    // Keep the shared disposable fixture phrase for restart/other steps.
    await changeVaultPassphrase(run.page, VAULT_PASSPHRASE, { locked })
    if ((await run.client.vault.status()).state !== "unlocked")
      failures.push(
        "Explicit unlock after passphrase change was not reflected by gateway",
      )
    await closeSettings(run.page)
  })
  if (failures.length === 0) await replyStep(run, step, failures)
}
