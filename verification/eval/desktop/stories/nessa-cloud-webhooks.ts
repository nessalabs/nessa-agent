import assert from "node:assert/strict"
import { createHmac } from "node:crypto"
import { readdirSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { settled } from "../conversations.ts"
import { PretendWebhookInbox } from "../pretend-webhook-inbox.ts"
import { cloudUser, startStandInCloud } from "../stand-in-cloud.ts"

export default story(
  {
    rule: "NCHOOK-003",
    scenario: "webhooks-settings-tab-creates-and-revokes-hook",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const inbox: PretendWebhookInbox = new PretendWebhookInbox(
      cloudUser,
      () => cloud.devices.newestDevice,
      () => realTimer().wallNow!(),
    )
    const cloud = await startStandInCloud({
      routes: (asked, req, res) => inbox.answers(asked, req, res),
      sockets: (asked, req, socket, head) => inbox.connects(asked, req, socket, head),
    })

    try {
      const configPath = cloud.writeConfig(world.server.directory)
      await world.server.restart({ env: { NESSA_CLOUD_APP: configPath } })

      const ownerApp = await people.owner.app()
      const ownerClient = await people.owner.client()
      const vault = await ownerClient.vault.status()
      const passphrase = "eval-nessa-cloud-webhooks-passphrase"
      if (vault.state === "unconfigured") {
        await ownerClient.vault.setup(passphrase)
      } else if (vault.state === "locked") {
        await ownerClient.vault.unlock(passphrase)
      }

      const conversationId = (await ownerApp.conversation.create({ agent: "codex" }))
        .conversationId
      await ownerApp.conversation.submit(
        ownerApp.conversation.prepare(conversationId, "Webhook target chat"),
      )
      assert.equal(
        await settled(ownerApp, conversationId, "Webhook target chat", abort),
        "completed",
      )

      const window = await people.owner.window("chromium")
      const page = window.page

      await openSettingsTab(page, abort, "Connections", "Webhooks")
      const signInFromWebhooks = page.locator('[data-webhooks="sign-in"]')
      await waitFor(
        () => signInFromWebhooks.count(),
        (count) => count === 1,
        abort,
        "Webhooks tab to prompt Nessa Cloud sign-in while signed out",
      )
      await signInFromWebhooks.click()

      const googleBtn = page.locator('[data-nessa-cloud="continue"]')
      await waitFor(
        () => googleBtn.count(),
        (count) => count === 1,
        abort,
        "Sign-in dialog provider choices to appear",
      )
      const popupPromise = page.context().waitForEvent("page")
      await googleBtn.click()
      const popup = await popupPromise
      await popup.waitForLoadState("domcontentloaded")
      const popupText = await popup.locator("body").innerText()
      assert.match(popupText, /Nessa is connected to Nessa Cloud/)
      await popup.close()

      const openCreateBtn = page.locator('[data-webhooks="open-create"]')
      await waitFor(
        () => openCreateBtn.count(),
        (count) => count === 1,
        abort,
        "Webhooks tab to transition to connected Create webhook… view",
      )
      await openCreateBtn.click()

      const labelInput = page.locator('[data-webhooks="label-input"]')
      await waitFor(
        () => labelInput.count(),
        (count) => count === 1,
        abort,
        "Create webhook dialog to open",
      )
      await labelInput.fill("GitHub PR webhook")
      const convChoice = page.locator('[data-webhooks="conversation-choice"]')
      if ((await convChoice.getAttribute("data-choice")) !== conversationId) {
        await convChoice.click()
        await page
          .locator(`[role="menuitemradio"][data-value="${conversationId}"]`)
          .click()
      }
      await page.locator('[data-webhooks="submit-create"]').click()

      const secretPre = page.locator('[data-webhooks="created-secret"]')
      await waitFor(
        () => secretPre.count(),
        (count) => count === 1,
        abort,
        "One-time signing secret to render",
      )
      const signingSecretHex = (await secretPre.innerText()).trim()
      assert.equal(signingSecretHex.length, 64)
      await page.locator('[data-webhooks="done"]').click()

      await waitFor(
        () => inbox.listeners,
        (count) => count === 1,
        abort,
        "the gateway to listen to its inbox once there is an address",
      )
      const [address] = inbox.addresses
      assert.ok(address, "the address was made at the cloud")
      assert.equal(address.name, "github", "the cloud is not told the person's own name")
      const hookId = address.hook
      const signedBy = (secret: string, title: string) => {
        const body = JSON.stringify({
          action: "opened",
          repository: { full_name: "nessalabs/nessa-agent" },
          sender: { login: "octocat" },
          pull_request: {
            title,
            html_url: "https://github.com/nessalabs/nessa-agent/pull/999",
          },
        })
        const signature = createHmac("sha256", secret).update(body).digest("hex")
        return {
          headers: {
            "x-github-event": "pull_request",
            "x-github-delivery": title,
            "x-hub-signature-256": `sha256=${signature}`,
          },
          body,
        }
      }
      inbox.receives(address.url, signedBy("somebody-else", "Forged webhook"))
      const last = inbox.receives(
        address.url,
        signedBy(signingSecretHex, "Live webhook delivery"),
      )
      await waitFor(
        () => inbox.confirmed.includes(last),
        (confirmed) => confirmed,
        abort,
        "the gateway to save both webhooks and confirm them",
      )

      await waitFor(
        async () => {
          const read = await ownerApp.conversation.read(conversationId)
          return JSON.stringify(read)
        },
        (serialized) => serialized.includes("Live webhook delivery"),
        abort,
        "the chat to have the webhook's message",
      )

      const chat = JSON.stringify(await ownerApp.conversation.read(conversationId))
      assert.ok(!chat.includes("Forged webhook"), "a forged webhook starts nothing")

      await openSettingsTab(page, abort, "Connections", "Accounts")
      await openSettingsTab(page, abort, "Connections", "Webhooks")
      await page.locator("[data-dead-letter-row]").waitFor()
      const setAside = await page.locator("[data-dead-letter-row]").allInnerTexts()
      assert.equal(setAside.length, 1)
      assert.match(setAside[0]!, /signature doesn.t match/)

      inbox.isAway = true
      await openCreateBtn.click()
      await labelInput.fill("Made during an outage")
      await page.locator('[data-webhooks="submit-create"]').click()
      const dialog = page.locator('[data-webhooks="create-dialog"]')
      const shown = await dialog.locator(".cloud-error-code code").innerText()
      assert.ok(
        inbox.runsRefused.includes(shown.replaceAll("-", "")),
        "[DEVRUN-008] the cloud was asked under the code on the page",
      )
      await dialog.getByRole("button", { name: "Cancel" }).click()
      inbox.isAway = false

      const confirmRevoke = page.locator('[data-webhooks="confirm-revoke"]')
      await page.locator(`[data-webhooks="more-${hookId}"]`).click()
      await page.locator(`[data-webhooks="revoke-${hookId}"]`).click()
      await waitFor(
        () => confirmRevoke.count(),
        (count) => count === 1,
        abort,
        "Revoke confirmation dialog to open",
      )
      await confirmRevoke.click()
      await waitFor(
        () => page.locator(`[data-webhook-row="${hookId}"]`).count(),
        (count) => count === 0,
        abort,
        "Revoked webhook row to disappear",
      )
      await waitFor(
        () => inbox.addresses.length,
        (count) => count === 0,
        abort,
        "no address to stay at the cloud, also not the one from the outage",
      )

      const auditFiles = readdirSync(world.server.directory, {
        recursive: true,
        encoding: "utf8",
      }).filter((entry) => entry.replaceAll("\\", "/").includes("audit/nessa-cloud/"))
      assert.ok(auditFiles.some((name) => name.endsWith("-hook-created.json")))
      assert.ok(auditFiles.some((name) => name.endsWith("-hook-delivery-admitted.json")))
      assert.ok(auditFiles.some((name) => name.endsWith("-hook-revoked.json")))

      assert.deepEqual(window.errors(), [])
    } finally {
      inbox.close()
      await cloud.close()
    }
  },
)
