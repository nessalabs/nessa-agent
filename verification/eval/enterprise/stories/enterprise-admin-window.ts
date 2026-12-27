import assert from "node:assert/strict"
import {
  closeSettings,
  enterprise,
  enterpriseOf,
  openSettings,
  settingsPanel,
  story,
  waitFor,
  waitForDirectorySync,
} from "../../src/index.ts"
import { signInWithToken } from "../../src/person.ts"
import { realTimer } from "../../src/time.ts"
import { windows } from "../../src/window.ts"
import { signInHostedSession, type HostedSession } from "../hosted-window.ts"

const FOUNDER = "founder"
const ORGANIZATION_ADMIN = "admin_a"
const INVITED = "Eval Invited Organization"
const LOOK_MS = 30_000

export default story(
  {
    rule: "ENTORG-033",
    scenario: "admin-signs-in-from-the-window",
    needs: ["world.local", "enterprise.authority", "world.window.chromium"],
    world: { gateway: enterprise({ linked: true, joined: false }) },
  },
  async ({ world, abort }) => {
    const harness = enterpriseOf(world)
    const opened = windows(world.controlDir)
    const sessions: HostedSession[] = []
    try {
      assert.ok(world.gateway, "world has an organization gateway")
      const gatewayUrl = world.gateway.url
      await waitForDirectorySync(harness.idp, realTimer())
      const signedIn = async (user: string) => {
        const session = await signInHostedSession(
          gatewayUrl,
          user,
          () => world.clock.wallNow(),
          "eval-ent-admin-window",
        )
        sessions.push(session)
        const held = await session.signIn.tokens()
        assert.ok(held, `${user} has a token`)
        const { page } = await opened.open(
          "chromium",
          (page) =>
            signInWithToken(page, new URL(gatewayUrl).origin, held.token, realTimer()),
          { bypassCSP: true },
        )
        return {
          client: session.client,
          page,
          panel: page.locator(settingsPanel),
          dialog: page.locator(".enterprise-dialog"),
        }
      }

      const joiner = await signedIn(ORGANIZATION_ADMIN)
      const before = await joiner.client.organization.getEnterprise()
      assert.equal(before.ofOne, true, "the organization starts alone")
      const keys = await joiner.client.organization.listKeys()
      assert.ok(keys.items[0], "the organization has a signing key")
      const invite = await harness.invite("Eval Organization", {
        organization: keys.organizationId,
        key: keys.items[0],
        ofOne: before.enterpriseId,
      })
      const known = await joiner.client.organization.getEnterpriseInvite({
        token: invite.token,
      })

      await openSettings(joiner.page, abort, "Organization")
      await joiner.page.getByRole("button", { name: "Join an enterprise…" }).click()
      await joiner.dialog.getByLabel("Invite link").fill(invite.token)
      await joiner.dialog.getByRole("button", { name: "Next" }).click()
      await joiner.dialog
        .locator(".enterprise-fingerprint", { hasText: known.fingerprint })
        .waitFor({ timeout: LOOK_MS })
      await joiner.dialog.getByRole("button", { name: "Join", exact: true }).click()
      await joiner.dialog.waitFor({ state: "detached", timeout: LOOK_MS })
      const joined = await waitFor(
        () => joiner.client.organization.getEnterprise(),
        (status) => !status.ofOne,
        abort,
        "the gateway to hold the joined enterprise's view",
      )
      assert.equal(joined.enterpriseId, harness.enterprise)
      assert.equal(joined.role, "member", "an organization admin is no enterprise admin")
      await openSettings(joiner.page, abort, "Enterprise")
      await joiner.panel
        .locator(".enterprise-meta", { hasText: "Member · Updated" })
        .waitFor({ timeout: LOOK_MS })
      assert.equal(
        await joiner.panel.locator('[data-enterprise-section="people"]').count(),
        0,
        "a member is not shown the people list",
      )

      const { client, page, panel, dialog } = await signedIn(FOUNDER)
      await waitFor(
        () => client.organization.getEnterprise(),
        (status) => status.role === "admin",
        abort,
        "the founder to be the enterprise's admin here",
      )
      await openSettings(page, abort, "Enterprise")
      const served = panel.locator('[data-enterprise="served"]')
      await served
        .locator(".enterprise-meta", { hasText: "Admin · Updated" })
        .waitFor({ timeout: LOOK_MS })
      const admins = served.locator('[data-enterprise-section="admins"]')
      await admins.locator(".teams-item").first().waitFor({ timeout: LOOK_MS })
      const people = served.locator('[data-enterprise-section="people"]')
      await people.locator("[data-person-row]").first().waitFor({ timeout: LOOK_MS })

      harness.idp.signInAs(FOUNDER)
      const signInsBefore = harness.idp.asked.token
      const browser = page.context().waitForEvent("page", { timeout: LOOK_MS })
      await served.getByRole("button", { name: /Invite/ }).click()
      await dialog.getByLabel("Organization name").fill(INVITED)
      await dialog.getByRole("button", { name: "Create invite" }).click()
      await browser
      const shown = await dialog
        .locator(".enterprise-link code")
        .textContent({ timeout: LOOK_MS })
      assert.ok(shown, "the window shows the new invite once")
      assert.equal(
        harness.idp.asked.token,
        signInsBefore + 1,
        "one change asked for one sign-in",
      )
      await dialog.getByRole("button", { name: "Done" }).click()

      const row = served
        .locator('[data-enterprise-section="invited"] [data-invite]')
        .filter({ hasText: INVITED })
      await row.waitFor({ timeout: LOOK_MS })
      const listed = await client.organization.listEnterpriseInvites()
      assert.equal(
        listed.items.filter((each) => each.organizationName === INVITED).length,
        1,
        "the enterprise holds the invite the window made",
      )

      harness.idp.signInAs(ORGANIZATION_ADMIN)
      await row.getByRole("button", { name: "Withdraw" }).click()
      await served
        .locator('[data-enterprise-section="invited"] .teams-refusal')
        .filter({ hasNotText: "Confirm it’s you" })
        .waitFor({ timeout: LOOK_MS })
      assert.equal(await row.count(), 1, "another account's sign-in changes nothing")

      harness.idp.signInAs(FOUNDER)
      await row.getByRole("button", { name: "Withdraw" }).click()
      await row.waitFor({ state: "detached", timeout: LOOK_MS })
      const left = await client.organization.listEnterpriseInvites()
      assert.equal(
        left.items.filter((each) => each.organizationName === INVITED).length,
        0,
        "the withdrawn invite is gone from the enterprise",
      )
      await closeSettings(page, abort)
    } finally {
      for (const session of sessions) session.client.close()
      await opened.close()
      await harness.calm()
    }
  },
)
