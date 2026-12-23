import assert from "node:assert/strict"
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import contract from "../../../../protocol/defaults/vault-contract.json" with { type: "json" }

const FOUR_DIGITS = "7391"
const NEW_FOUR_DIGITS = "8046"

export default story(
  {
    rule: "VAULTSCREEN-009",
    scenario: "four-digits-in-the-window",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "fault.keyStore",
      "clock.warp.monotonic",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      clock: { kind: "sim", reaches: "gateway" },
    },
  },
  async ({ world, people, abort }) => {
    mkdirSync(join(world.controlDir, "key-store"))
    await world.server.restart()

    const { page } = await people.owner.window("chromium")
    const dialog = page
      .getByRole("dialog")
      .filter({ has: page.locator(".vault-dialog") })
      .last()
    const field = (name: string) => dialog.getByLabel(name, { exact: true })
    const press = (name: string) =>
      dialog.getByRole("button", { name, exact: true }).click()
    const shows = (words: string) =>
      waitFor(
        async () => (await dialog.count()) === 1 && (await dialog.innerText()),
        (text) => text !== false && text.includes(words),
        abort,
        `the vault dialog to say "${words}"`,
      )
    const closed = () =>
      waitFor(
        () => dialog.count(),
        (count) => count === 0,
        abort,
        "the vault dialog to close",
      )
    const askChange = () =>
      page
        .locator('[data-setting="vault-passphrase"]')
        .getByRole("button", { name: "Change password", exact: true })
        .click()
    const codeRow = page.locator('[data-setting="vault-recovery-code"]')

    await openSettings(page, abort, "Security")
    await waitFor(
      () => codeRow.innerText(),
      (text) => text.includes("Not set"),
      abort,
      "Settings to say that no recovery code is set",
    )
    await askChange()
    await shows("4 digits or more")
    await field("Password").fill(FOUR_DIGITS)
    await field("Password again").fill(FOUR_DIGITS)
    await press("Create vault")
    await shows("Keep your recovery code")
    const code = await dialog.locator("[data-recovery-code]").innerText()
    await press("I’ve saved it")
    await field("Recovery code").fill("AAAA")
    await press("Confirm")
    await waitFor(
      () => dialog.getByRole("alert").count(),
      (count) => count === 1,
      abort,
      "a code that is not the one shown to be refused",
    )
    await field("Recovery code").fill(code.toLowerCase().replaceAll("-", " "))
    await press("Confirm")
    await shows("Change vault password")
    await press("Cancel")
    await closed()
    await waitFor(
      () => codeRow.innerText(),
      (text) => /Set .*\d{4}/.test(text) && text.includes("Make a new code"),
      abort,
      "Settings to say since when the recovery code is set",
    )

    const owner = (await people.owner.client()).calls.account
    await owner.lockVault().catch(() => undefined)
    await world.server.restart()
    const relocked = (await people.owner.client()).calls.account
    assert.equal((await relocked.getVaultStatus()).state, "locked")
    await page.reload()
    await openSettings(page, abort, "Security")
    await askChange()
    await shows("Unlock Nessa")
    for (let tried = 0; tried < contract.failedAttempts; tried += 1) {
      await waitFor(
        () => field("Password").isEnabled(),
        (ready) => ready,
        abort,
        "the password field to take another try",
      )
      await field("Password").fill("5827")
      await press("Unlock")
    }
    await shows("Too many wrong passwords.")
    assert.equal(await field("Password").isDisabled(), true)
    await shows("Try again in")

    await press("Use recovery code")
    await field("Recovery code").fill(code)
    await press("Unlock")
    await shows("Set a new password")
    await field("New password").fill(NEW_FOUR_DIGITS)
    await field("New password again").fill(NEW_FOUR_DIGITS)
    await press("Set password")
    await shows("Change vault password")
    await press("Cancel")
    await closed()

    await world.server.restart()
    const after = (await people.owner.client()).calls.account
    assert.equal(
      (await after.unlockVault({ passphrase: NEW_FOUR_DIGITS })).state,
      "unlocked",
    )
  },
)
