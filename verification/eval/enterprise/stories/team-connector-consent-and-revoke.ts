import assert from "node:assert/strict"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { FormBrowser, startFakeTeamOAuth } from "../fake-team-oauth.ts"
import { refusalCode } from "../group-turns.ts"

const REVOKE_TIMEOUT_MS = 10_000

const fieldOf = (html: string, name: string) =>
  new RegExp(`name=${name} value="([^"]+)"`).exec(html)?.[1]

export default story(
  {
    rule: "CONN-005",
    scenario: "consent-prompt",
    needs: ["world.local", "people.window", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, seed, abort }) => {
    const provider = await startFakeTeamOAuth(() => world.clock.wallNow())
    try {
      await world.server.restart({ env: provider.environment })

      const admin = await people.owner.client()
      const listed = await admin.calls.organization.listGroups()
      const root = listed.groups.find((each) => each.parentId === null)
      assert.ok(root, "organization has a root group")
      const group = await admin.calls.organization.createGroup({
        revision: listed.revision,
        parentId: root.id,
        name: `cr-${seed}`,
      })

      const revision = async () =>
        (await admin.calls.organization.listConnectors()).revision
      const created = await admin.calls.organization.createConnector({
        revision: await revision(),
        ownerId: group.groupId,
        kind: "remote_mcp",
        name: `cr-${seed}`,
        url: provider.resource,
      })
      const connectorId = created.connectorId

      const status = async () => {
        const { connectors } = await admin.calls.organization.listConnectors({
          ownerId: group.groupId,
        })
        const found = connectors.find((each) => each.connectorId === connectorId)
        return found ? `${found.status}:${found.generation ?? "-"}` : "missing"
      }

      const openAttempt = async (account: string, browser: FormBrowser) => {
        const authorized = await admin.calls.organization.authorizeConnector({
          revision: await revision(),
          connectorId,
        })
        assert.equal(authorized.status, "pending_consent")
        assert.ok(authorized.consentUrl, "pending_consent includes consentUrl")
        assert.ok(authorized.attemptId, "pending_consent includes attemptId")

        const preview = await new FormBrowser().get(authorized.consentUrl)
        assert.equal(preview.status, 200, "start page preview answers 200")

        const forged = await new FormBrowser().get(authorized.consentUrl, {
          method: "POST",
          body: "action=confirm",
          origin: "https://elsewhere.test",
        })
        assert.equal(forged.status, 403, "cross-origin Continue is refused 403")

        const started = await browser.get(authorized.consentUrl, {
          method: "POST",
          body: "action=confirm",
        })
        assert.equal(started.status, 303, "opener Continue redirects 303")
        assert.ok(started.location, "Continue redirect includes Location")

        const again = await new FormBrowser().get(authorized.consentUrl, {
          method: "POST",
          body: "action=confirm",
        })
        assert.equal(again.status, 404, "start link opened a second time answers 404")

        const consent = new URL(started.location)
        assert.equal(consent.searchParams.get("prompt"), "consent")
        assert.equal(consent.searchParams.get("code_challenge_method"), "S256")
        assert.equal(consent.searchParams.get("state"), `local.${authorized.attemptId}`)

        provider.consentAs(account)
        const callback = provider.approve(started.location)
        assert.ok(callback, "provider returns callback URL")
        return { callback, attemptId: authorized.attemptId }
      }

      assert.equal(await status(), "needs_consent:-")

      const opener = new FormBrowser()
      const lured = await openAttempt("victim@example.test", opener)
      const delivered = await new FormBrowser().get(lured.callback)
      assert.equal(delivered.status, 403, "callback from another browser is refused 403")
      assert.equal(
        provider.codes().length,
        0,
        "a code delivered by another browser is never exchanged",
      )
      const late = await opener.get(lured.callback)
      assert.equal(
        late.status,
        404,
        "opener callback after other browser ends answers 404",
      )
      assert.equal(await status(), "needs_consent:-")

      const admins = new FormBrowser()
      const injected = await openAttempt("mallory@other.test", admins)
      const redirectToConfirm = await admins.get(injected.callback)
      assert.ok(redirectToConfirm.location, "callback redirects to confirm page")
      const shown = await admins.get(redirectToConfirm.location)
      assert.equal(shown.status, 200)
      assert.ok(
        shown.text.includes("mallory@other.test"),
        "confirm page shows the account returned by the provider",
      )
      const cancelled = await admins.get(
        new URL("/oauth/confirm", injected.callback).toString(),
        {
          method: "POST",
          body: new URLSearchParams({
            attempt: fieldOf(shown.text, "attempt") ?? "",
            confirm: fieldOf(shown.text, "confirm") ?? "",
            action: "cancel",
          }).toString(),
        },
      )
      assert.equal(cancelled.status, 200)
      assert.equal(await status(), "needs_consent:-")

      const window = await people.owner.window("chromium")
      try {
        const browser = window.page.context().browser()
        assert.ok(browser, "chromium window has a browser instance")
        const context = await browser.newContext({ ignoreHTTPSErrors: true })
        try {
          const authorized = await admin.calls.organization.authorizeConnector({
            revision: await revision(),
            connectorId,
          })
          assert.equal(authorized.status, "pending_consent")
          assert.ok(authorized.consentUrl)
          provider.consentAs("admin@team.test")

          const tab = await context.newPage()
          const start = await tab.goto(authorized.consentUrl)
          assert.equal(start?.status(), 200)
          await tab.getByRole("button", { name: "Continue to sign in" }).click()
          await tab.waitForURL((url) => url.pathname === "/oauth/confirm", {
            timeout: 15_000,
          })
          await tab.locator("h1", { hasText: "Confirm the account" }).waitFor({
            timeout: 15_000,
          })
          assert.ok(
            (await tab.content()).includes("admin@team.test"),
            "real browser confirm page shows admin@team.test",
          )
          await tab.getByRole("button", { name: "Use this account" }).click()
          await tab.locator("h1", { hasText: "Connected" }).waitFor({ timeout: 15_000 })
        } finally {
          await context.close()
        }
      } finally {
        await window.close()
      }

      assert.equal(await status(), "ready:1")
      assert.ok(provider.codes().length > 0, "provider saw code exchange")

      const revoked = await admin.calls.organization.revokeConnector({
        revision: await revision(),
        connectorId,
      })
      assert.equal(revoked.applied, true)
      assert.equal(await status(), "needs_consent:-")

      await waitFor(
        async () => provider.revocations().length > 0,
        (told) => told,
        AbortSignal.any([abort, AbortSignal.timeout(REVOKE_TIMEOUT_MS)]),
        "revoke to notify the provider revocation endpoint",
      )

      assert.equal(
        await refusalCode(
          admin.calls.organization.authorizeConnector({
            revision: (await revision()) + 1,
            connectorId,
          }),
        ),
        "revision_conflict",
        "authorize at a stale revision is refused revision_conflict",
      )
    } finally {
      await provider.close()
    }
  },
)
