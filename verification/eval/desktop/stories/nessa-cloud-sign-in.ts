import assert from "node:assert/strict"
import { generateKeyPairSync, sign } from "node:crypto"
import { readdirSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { gateway, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"

const ADMISSION_CONTEXT = Buffer.from("nessa-hooks-admission-v1\0", "utf8")

export default story(
  {
    rule: "NCLOUD-003",
    scenario: "modal-launches-provider-in-external-browser",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519")
    const spki = publicKey.export({ format: "der", type: "spki" })
    const rawIssuerPublicKeyHex = Buffer.from(spki.subarray(spki.length - 32)).toString(
      "hex",
    )

    const seenProviders: string[] = []
    let hooksOrigin = ""

    const cloudServer = createServer((req, res) => {
      const parsed = new URL(req.url ?? "/", "http://127.0.0.1")
      if (parsed.pathname !== "/desktop/enroll") {
        res.writeHead(404).end()
        return
      }
      const gatewayKey = parsed.searchParams.get("gateway_key") ?? ""
      const redirectUri = parsed.searchParams.get("redirect_uri") ?? ""
      const state = parsed.searchParams.get("state") ?? ""
      const provider = parsed.searchParams.get("provider") ?? ""
      seenProviders.push(provider)

      const exp = 2_100_000_000
      const claims = {
        user_id: "user_eval_cloud_1",
        gateway_key: gatewayKey,
        tier: "pro",
        max_gateways: 500,
        limits: {
          max_body_bytes: 262_144,
          max_header_bytes: 8_192,
          burst_per_min_per_hook: 60,
          daily_ingest_events: 1_000,
          daily_egress_bytes: 52_428_800,
          max_hooks_per_gateway: 10,
          max_gateways_per_user: 500,
          max_queued_events: 250,
          max_queued_bytes: 10_485_760,
          delivery_ttl_secs: 172_800,
        },
        iat: 1_750_000_000,
        exp,
      }
      const payloadBytes = Buffer.from(JSON.stringify(claims), "utf8")
      const signature = sign(
        null,
        Buffer.concat([ADMISSION_CONTEXT, payloadBytes]),
        privateKey,
      )
      const admissionToken = `${payloadBytes.toString("base64url")}.${signature.toString("base64url")}`
      const bundle = Buffer.from(
        JSON.stringify({
          userId: "user_eval_cloud_1",
          username: "eval-octo",
          email: "eval-octo@example.com",
          tier: "pro",
          expiresAt: exp,
          hooksUrl: hooksOrigin,
          relayUrl: "127.0.0.1:443",
          hooksAdmissionToken: admissionToken,
        }),
        "utf8",
      ).toString("base64url")

      const callback = new URL(redirectUri)
      callback.searchParams.set("state", state)
      callback.searchParams.set("bundle", bundle)
      res.writeHead(302, { location: callback.toString() }).end()
    })

    await new Promise<void>((resolve) => cloudServer.listen(0, "127.0.0.1", resolve))
    const port = (cloudServer.address() as AddressInfo).port
    const baseUrl = `http://127.0.0.1:${port}`
    hooksOrigin = baseUrl

    try {
      const configPath = join(world.server.directory, "nessa-cloud-eval.json")
      writeFileSync(
        configPath,
        JSON.stringify({
          webUrl: baseUrl,
          hooksUrl: hooksOrigin,
          devicesUrl: hooksOrigin,
          issuerPublicKey: rawIssuerPublicKeyHex,
        }),
      )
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
      await popup.close()

      assert.deepEqual(seenProviders, ["google"])

      const row = page.locator('[data-setting="nessa-cloud"]')
      await waitFor(
        () => row.innerText(),
        (text) => text.includes("Connected as eval-octo · Pro"),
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
      await new Promise<void>((resolve) => cloudServer.close(() => resolve()))
    }
  },
)
