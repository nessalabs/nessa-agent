import assert from "node:assert/strict"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"
import { putOffLaunchUnlock, UNLOCK_DIALOG, vaultStatus } from "../pages/vault.ts"

const CHANGE_DIALOG = "[data-vault-change]"

const INITIAL_PHRASE = "cobalt-orchard-initial-vault-phrase"
const UPDATED_PHRASE = "amber-harbor-updated-vault-phrase"

type VaultRequest = {
  operation: "status" | "setup" | "unlock" | "lock" | "changePassphrase"
  passphrase?: string
}

export default story(
  {
    rule: "VAULTPASS-001",
    scenario: "vault-passphrase-change-seals-and-unlocks-with-new-phrase",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    let vaultState: "locked" | "unlocked" = "locked"
    let currentPhrase = INITIAL_PHRASE
    let changeCount = 0

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      desktopHost: true,
      methods: [
        "gateway.getHealth",
        "connection.get",
        "window.publish",
        "sessions.followList",
        "follows.stop",
        "projects.list",
        "mcpServers.list",
        "terminals.list",
        "agents.listDetails",
        "agents.list",
        "voice.getStatus",
        "shares.listReceived",
        "shares.getCandidates",
        "organization.getLink",
        "budgets.list",
        "credentials.list",
        "vault.getStatus",
      ],
      beforeGoto: async (page) => {
        await page.exposeFunction("__NESSA_VAULT_COMMAND", (request: VaultRequest) => {
          if (request.operation === "status") {
            return { ok: true, status: vaultStatus(vaultState) }
          }
          if (request.operation === "lock") {
            vaultState = "locked"
            return { ok: true, status: vaultStatus("locked") }
          }
          if (request.operation === "unlock") {
            if (request.passphrase !== currentPhrase) {
              return { ok: false, code: "vault_wrong_passphrase" }
            }
            vaultState = "unlocked"
            return { ok: true, status: vaultStatus("unlocked") }
          }
          if (request.operation === "changePassphrase") {
            if (vaultState !== "unlocked") {
              return { ok: false, code: "vault_locked" }
            }
            currentPhrase = request.passphrase ?? currentPhrase
            vaultState = "locked"
            changeCount += 1
            return { ok: true, status: { state: "locked" } }
          }
          return { ok: false, code: "unavailable" }
        })
      },
      handle: (method) => {
        if (method === "vault.getStatus") {
          return { ok: true, payload: vaultStatus(vaultState) }
        }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before opening Settings",
      )
      await putOffLaunchUnlock(page, abort)
      await openSettings(page, abort, "Security")
      await page.getByRole("button", { name: "Change password", exact: true }).click()

      const unlockDialog = page.locator(UNLOCK_DIALOG)
      await waitFor(
        () => unlockDialog.count(),
        (count) => count === 1,
        abort,
        "vault unlock dialog to appear when Change password meets a locked vault",
      )
      const insideSettings = await unlockDialog.evaluate((node) =>
        Boolean(node.closest("[data-settings-layers]")),
      )
      assert.equal(
        insideSettings,
        true,
        "unlock dialog must render inside Settings layers",
      )

      await unlockDialog.getByLabel("Password", { exact: true }).fill(INITIAL_PHRASE)
      await unlockDialog.getByRole("button", { name: "Unlock", exact: true }).click()
      await waitFor(
        () => unlockDialog.count(),
        (count) => count === 0,
        abort,
        "unlock dialog to close after initial unlock",
      )
      assert.equal(vaultState, "unlocked")

      const changeDialog = page.locator(CHANGE_DIALOG)
      await waitFor(
        () => changeDialog.count(),
        (count) => count === 1,
        abort,
        "Change password dialog to open",
      )
      await changeDialog.getByLabel("New password", { exact: true }).fill(UPDATED_PHRASE)
      await changeDialog
        .getByLabel("New password again", { exact: true })
        .fill(UPDATED_PHRASE)
      await changeDialog
        .getByRole("button", { name: "Change password", exact: true })
        .click()

      await waitFor(
        async () =>
          (await changeDialog.count()) > 0
            ? changeDialog.getAttribute("data-vault-change")
            : null,
        (kind) => kind === "finished",
        abort,
        "Change password dialog to report finished state",
      )
      assert.equal(changeCount, 1)
      assert.equal(vaultState, "locked", "passphrase change must seal the vault")

      await changeDialog
        .getByRole("button", { name: "Unlock vault", exact: true })
        .click()
      await waitFor(
        () => unlockDialog.count(),
        (count) => count === 1,
        abort,
        "Unlock dialog to appear after clicking Unlock vault",
      )

      await unlockDialog.getByLabel("Password", { exact: true }).fill(INITIAL_PHRASE)
      await unlockDialog.getByRole("button", { name: "Unlock", exact: true }).click()
      await waitFor(
        () => unlockDialog.getByRole("alert").count(),
        (count) => count === 1,
        abort,
        "old passphrase to be rejected after passphrase change",
      )
      assert.equal(vaultState, "locked")

      await unlockDialog.getByLabel("Password", { exact: true }).fill(UPDATED_PHRASE)
      await unlockDialog.getByRole("button", { name: "Unlock", exact: true }).click()
      await waitFor(
        () => unlockDialog.count(),
        (count) => count === 0,
        abort,
        "unlock dialog to close after unlocking with the new passphrase",
      )
      assert.equal(vaultState, "unlocked")

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
