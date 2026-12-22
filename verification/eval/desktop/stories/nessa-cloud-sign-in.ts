import assert from "node:assert/strict"
import { readdirSync } from "node:fs"
import { gateway, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { cloudUser, startStandInCloud } from "../stand-in-cloud.ts"

export default story(
  {
    rule: "NCLOUD-003",
    scenario: "modal-launches-provider-in-external-browser",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const cloud = await startStandInCloud()

    try {
      const configPath = cloud.writeConfig(world.server.directory)
      await world.server.restart({ env: { NESSA_CLOUD_APP: configPath } })

      const ownerClient = await people.owner.client()
      const vault = await ownerClient.vault.status()
      const passphrase = "eval-nessa-cloud-vault-passphrase"
      if (vault.state === "unconfigured") {
        await ownerClient.vault.setup(passphrase)
      } else if (vault.state === "locked") {
        await ownerClient.vault.unlock(passphrase)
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

      const googleButton = page.locator('[data-nessa-cloud-provider="google"]')
      await waitFor(
        () => googleButton.count(),
        (count) => count === 1,
        abort,
        "native Nessa Cloud modal provider buttons to appear",
      )

      const popupPromise = page.context().waitForEvent("page")
      await googleButton.click()
      const popup = await popupPromise
      await popup.waitForLoadState("domcontentloaded")
      const popupText = await popup.locator("body").innerText()
      assert.match(popupText, /Nessa is connected to Nessa Cloud/)
      const kept = new URL(popup.url()).searchParams.get("bundle") ?? ""
      assert.ok(kept.length > 0)
      const readable = Buffer.from(kept, "base64url").toString("latin1")
      for (const said of ["eval-octo", cloudUser, cloud.accountToken()])
        assert.ok(!readable.includes(said), "the browser's address says who signed in")
      await popup.close()

      assert.deepEqual(cloud.providers, ["google"])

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
