import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const UNLOCK_DIALOG = '[data-vault-dialog="unlock"]'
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
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
        "vault.status",
      ],
      beforeGoto: async (page) => {
        await page.exposeFunction("__NESSA_VAULT_COMMAND", (request: VaultRequest) => {
          if (request.operation === "status") {
            return { ok: true, status: { state: vaultState } }
          }
          if (request.operation === "lock") {
            vaultState = "locked"
            return { ok: true, status: { state: "locked" } }
          }
          if (request.operation === "unlock") {
            if (request.passphrase !== currentPhrase) {
              return { ok: false, code: "vault_wrong_passphrase" }
            }
            vaultState = "unlocked"
            return { ok: true, status: { state: "unlocked" } }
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
          return { ok: false, code: "vault_unavailable" }
        })
      },
      handle: (method) => {
        if (method === "vault.status") {
          return { ok: true, payload: { state: vaultState } }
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
      await page.keyboard.press("ControlOrMeta+,")
      await waitFor(
        () => page.locator(SETTINGS).isVisible(),
        (visible) => visible,
        abort,
        "Settings dialog to open",
      )
      await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).click()
      await page.locator(SETTINGS_TAB, { hasText: "Accounts" }).click()

      const unlockDialog = page.locator(UNLOCK_DIALOG)
      await waitFor(
        () => unlockDialog.count(),
        (count) => count === 1,
        abort,
        "vault unlock dialog to appear when vault starts locked",
      )
      const insideSettings = await unlockDialog.evaluate((node) =>
        Boolean(node.closest("[data-settings-layers]")),
      )
      assert.equal(
        insideSettings,
        true,
        "unlock dialog must render inside Settings layers",
      )

      await unlockDialog.getByLabel("Passphrase", { exact: true }).fill(INITIAL_PHRASE)
      await unlockDialog.getByRole("button", { name: "Unlock", exact: true }).click()
      await waitFor(
        () => unlockDialog.count(),
        (count) => count === 0,
        abort,
        "unlock dialog to close after initial unlock",
      )
      assert.equal(vaultState, "unlocked")

      await page.getByRole("button", { name: "Change passphrase", exact: true }).click()
      const changeDialog = page.locator(CHANGE_DIALOG)
      await waitFor(
        () => changeDialog.count(),
        (count) => count === 1,
        abort,
        "Change passphrase dialog to open",
      )
      await changeDialog
        .getByLabel("New passphrase", { exact: true })
        .fill(UPDATED_PHRASE)
      await changeDialog
        .getByLabel("Confirm new passphrase", { exact: true })
        .fill(UPDATED_PHRASE)
      await changeDialog
        .getByRole("button", { name: "Change passphrase", exact: true })
        .click()

      await waitFor(
        async () =>
          (await changeDialog.count()) > 0
            ? changeDialog.getAttribute("data-vault-change")
            : null,
        (kind) => kind === "finished",
        abort,
        "Change passphrase dialog to report finished state",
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

      await unlockDialog.getByLabel("Passphrase", { exact: true }).fill(INITIAL_PHRASE)
      await unlockDialog.getByRole("button", { name: "Unlock", exact: true }).click()
      await waitFor(
        () => unlockDialog.getByRole("alert").count(),
        (count) => count === 1,
        abort,
        "old passphrase to be rejected after passphrase change",
      )
      assert.equal(vaultState, "locked")

      await unlockDialog.getByLabel("Passphrase", { exact: true }).fill(UPDATED_PHRASE)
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
