import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const UNLOCK_DIALOG = '[data-vault-dialog="unlock"]'
const TOUCH_ID_ROW = '[data-setting="vault-touch-id"]'

const VAULT_PHRASE = "cobalt-orchard-touch-id-vault-phrase"

type VaultRequest = {
  operation: "status" | "setup" | "unlock" | "lock" | "changePassphrase"
  passphrase?: string
  remember?: boolean
}

type BiometricRequest = {
  operation: "status" | "unlock" | "forget"
}

export default story(
  {
    rule: "TOUCHID-001",
    scenario: "touch-id-offer-fingerprint-cancel-changed-and-disable",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    let vaultState: "locked" | "unlocked" = "locked"
    const touchId = {
      available: true,
      saved: null as string | null,
      answer: "pass" as "pass" | "cancel" | "changed",
      prompts: 0,
    }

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
            if (request.passphrase !== VAULT_PHRASE) {
              return { ok: false, code: "vault_wrong_passphrase" }
            }
            vaultState = "unlocked"
            if (request.remember && touchId.available) {
              touchId.saved = VAULT_PHRASE
            }
            return { ok: true, status: { state: "unlocked" } }
          }
          return { ok: false, code: "vault_unavailable" }
        })
        await page.exposeFunction(
          "__NESSA_VAULT_BIOMETRICS",
          (request: BiometricRequest) => {
            if (request.operation === "status") {
              return {
                available: touchId.available,
                saved: touchId.available && touchId.saved !== null,
              }
            }
            if (request.operation === "forget") {
              touchId.saved = null
              return { available: touchId.available, saved: false }
            }
            if (request.operation === "unlock") {
              touchId.prompts += 1
              if (touchId.answer === "cancel") {
                return { refused: "biometric_cancelled" }
              }
              if (touchId.answer === "changed") {
                touchId.saved = null
                return { refused: "biometric_changed" }
              }
              if (touchId.saved !== VAULT_PHRASE) {
                return { refused: "biometric_missing" }
              }
              vaultState = "unlocked"
              return { ok: true, status: { state: "unlocked" } }
            }
            return { available: false, saved: false }
          },
        )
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
        "workspace to mount before Touch ID flow",
      )

      const dialog = page.locator(UNLOCK_DIALOG)
      const remember = dialog.getByLabel("Use Touch ID to unlock next time", {
        exact: true,
      })
      const useTouchId = dialog.getByRole("button", { name: "Use Touch ID", exact: true })
      const toggle = page.locator(TOUCH_ID_ROW).getByRole("switch")

      const reopenLockedAccounts = async () => {
        if (await page.locator(SETTINGS).isVisible()) {
          await page.keyboard.press("Escape")
          await waitFor(
            () => page.locator(SETTINGS).count(),
            (count) => count === 0,
            abort,
            "Settings dialog to close before relocking",
          )
        }
        vaultState = "locked"
        await page.keyboard.press("ControlOrMeta+,")
        await waitFor(
          () => page.locator(SETTINGS).isVisible(),
          (visible) => visible,
          abort,
          "Settings dialog to reopen",
        )
        await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).click()
        await page.locator(SETTINGS_TAB, { hasText: "Accounts" }).click()
      }

      await reopenLockedAccounts()
      await waitFor(
        () => dialog.count(),
        (count) => count === 1,
        abort,
        "unlock dialog to appear with Touch ID offered",
      )
      assert.equal(
        await remember.isChecked(),
        true,
        "Touch ID checkbox must be ticked by default",
      )
      await dialog.getByLabel("Passphrase", { exact: true }).fill(VAULT_PHRASE)
      await dialog.getByRole("button", { name: "Unlock", exact: true }).click()
      await waitFor(
        () => dialog.count(),
        (count) => count === 0,
        abort,
        "unlock dialog to close after saving passphrase for Touch ID",
      )
      assert.equal(touchId.saved, VAULT_PHRASE)
      await waitFor(
        async () =>
          (await toggle.count()) > 0 ? toggle.getAttribute("aria-checked") : null,
        (checked) => checked === "true",
        abort,
        "Settings Touch ID switch to reflect saved passphrase",
      )

      await reopenLockedAccounts()
      await waitFor(
        async () => vaultState === "unlocked" && (await dialog.count()) === 0,
        (done) => done,
        abort,
        "passing fingerprint to unlock vault without keeping dialog open",
      )
      assert.equal(touchId.prompts, 1)

      touchId.answer = "cancel"
      await reopenLockedAccounts()
      await waitFor(
        async () => (await useTouchId.count()) === 1 && !(await useTouchId.isDisabled()),
        (ready) => ready,
        abort,
        "Use Touch ID button to re-enable after cancelled prompt",
      )
      assert.equal(await dialog.getByRole("alert").count(), 0)
      assert.equal(touchId.prompts, 2)

      touchId.answer = "pass"
      await useTouchId.click()
      await waitFor(
        async () => vaultState === "unlocked" && (await dialog.count()) === 0,
        (done) => done,
        abort,
        "Use Touch ID button to unlock after cancelled prompt",
      )

      touchId.answer = "changed"
      await reopenLockedAccounts()
      await waitFor(
        () =>
          dialog
            .getByRole("alert")
            .filter({ hasText: "Your fingerprints changed" })
            .count(),
        (count) => count === 1,
        abort,
        "changed fingerprints alert to appear",
      )
      assert.equal(touchId.saved, null)
      await waitFor(
        () => remember.count(),
        (count) => count === 1,
        abort,
        "Touch ID remember checkbox to return after fingerprints changed",
      )
      await dialog.getByLabel("Passphrase", { exact: true }).fill(VAULT_PHRASE)
      await dialog.getByRole("button", { name: "Unlock", exact: true }).click()
      await waitFor(
        () => dialog.count(),
        (count) => count === 0,
        abort,
        "unlock dialog to close after re-saving passphrase",
      )
      assert.equal(touchId.saved, VAULT_PHRASE)

      await waitFor(
        async () =>
          (await toggle.count()) > 0 ? toggle.getAttribute("aria-checked") : null,
        (checked) => checked === "true",
        abort,
        "Touch ID switch to show enabled before turning off",
      )
      await toggle.click()
      await waitFor(
        async () =>
          (await toggle.count()) > 0 &&
          (await toggle.getAttribute("aria-checked")) === "false" &&
          (await toggle.isDisabled()),
        (off) => off,
        abort,
        "Touch ID switch to turn off and disable with nothing saved",
      )
      assert.equal(touchId.saved, null)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
