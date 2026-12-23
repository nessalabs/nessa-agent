import assert from "node:assert/strict"
import { readdirSync } from "node:fs"
import { gateway, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { startStandInCloud } from "../stand-in-cloud.ts"

export default story(
  {
    rule: "NCLOUD-003",
    scenario: "modal-opens-the-sign-in-page-in-the-browser",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const cloud = await startStandInCloud()

    try {
      const configPath = cloud.writeConfig(world.server.directory)
      await world.server.restart({ env: { NESSA_CLOUD_APP: configPath } })

      const ownerClient = await people.owner.client()
      const vault = await ownerClient.calls.account.getVaultStatus()
      const passphrase = "eval-nessa-cloud-vault-passphrase"
      if (vault.state === "unconfigured") {
        await ownerClient.calls.account.createVault({ passphrase })
      } else if (vault.state === "locked") {
        await ownerClient.calls.account.unlockVault({ passphrase })
      }

      const window = await people.owner.window("chromium")
      const page = window.page
      await openSettingsTab(page, abort, "Connections", "Accounts")

      const signInButton = page.locator('[data-nessa-cloud="sign-in"]')
      await waitFor(
        () => signInButton.count(),
        (count) => count === 1,
        abort,
        "Nessa Cloud Sign in button to render",
      )
      await signInButton.click()

      const popupPromise = page.context().waitForEvent("page")
      await page.locator('[data-nessa-cloud="continue"]').click()
      const popup = await popupPromise
      await popup.getByText("Nessa is connected to Nessa Cloud").first().waitFor()
      const { pathname, search, hash } = new URL(popup.url())
      assert.deepEqual([pathname, search, hash], ["/nessa-cloud/callback", "", ""])
      await popup.close()

      assert.equal(cloud.devices.names.length, 1)

      const row = page.locator('[data-setting="nessa-cloud"]')
      await waitFor(
        () => row.innerText(),
        (text) => text.includes("Connected as eval-octo"),
        abort,
        "Nessa Cloud row to show connected account",
      )
      assert.equal(
        await page.locator('[data-nessa-cloud="dialog"]').count(),
        0,
        "sign-in modal closes automatically on connect",
      )

      await page.locator('[data-nessa-cloud="disconnect"]').click()
      await waitFor(
        () => page.locator('[data-nessa-cloud="sign-in"]').count(),
        (count) => count === 1,
        abort,
        "Disconnect to return row to Sign in…",
      )
      await waitFor(
        () => cloud.devices.names.length,
        (count) => count === 0,
        abort,
        "Nessa Cloud to hear that this computer signed out",
      )

      const auditFiles = readdirSync(world.server.directory, {
        recursive: true,
        encoding: "utf8",
      }).filter((entry) => entry.replaceAll("\\", "/").includes("audit/nessa-cloud/"))
      assert.ok(auditFiles.some((name) => name.endsWith("-connect-requested.json")))
      assert.ok(auditFiles.some((name) => name.endsWith("-connected.json")))
      assert.ok(auditFiles.some((name) => name.endsWith("-disconnect-requested.json")))
      assert.ok(auditFiles.some((name) => name.endsWith("-disconnected.json")))

      assert.deepEqual(window.errors(), [])
    } finally {
      await cloud.close()
    }
  },
)
