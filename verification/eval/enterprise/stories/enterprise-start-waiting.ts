import assert from "node:assert/strict"
import { readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import {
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

const FOUNDER = "admin_a"
const LOOK_MS = 30_000
const inviteFile = join(tmpdir(), `nessa-eval-waiting-invite-${process.pid}`)

export default story(
  {
    rule: "ENTORG-035",
    scenario: "start-what-waits",
    needs: ["world.local", "enterprise.authority", "world.window.chromium"],
    world: {
      gateway: enterprise({
        linked: true,
        joined: false,
        local: { environment: { NESSA_ENTERPRISE_INVITE_FILE: inviteFile } },
      }),
    },
  },
  async ({ world, abort }) => {
    const harness = enterpriseOf(world)
    const opened = windows(world.controlDir)
    let session: HostedSession | undefined
    try {
      assert.ok(world.gateway, "world has an organization gateway")
      const gatewayUrl = world.gateway.url
      await waitForDirectorySync(harness.idp, realTimer())
      session = await signInHostedSession(
        gatewayUrl,
        FOUNDER,
        () => world.clock.wallNow(),
        "eval-ent-start",
      )
      const { organization } = session.client
      const waits = async () => (await organization.getEnterpriseWaitingInvite()).token
      assert.equal(await waits(), null, "nothing waits before an invite is there")
      const { token } = await harness.invite("Eval Organization")
      writeFileSync(inviteFile, `${token}\n`, { mode: 0o600 })
      assert.equal(await waits(), token)
      const known = await organization.getEnterpriseInvite({ token })

      const held = await session.signIn.tokens()
      assert.ok(held, "the admin has a token")
      const { page } = await opened.open(
        "chromium",
        (page) =>
          signInWithToken(page, new URL(gatewayUrl).origin, held.token, realTimer()),
        { bypassCSP: true },
      )
      const dialog = page.locator(".enterprise-dialog")
      const start = page.getByRole("button", { name: "Start enterprise…" })
      await openSettings(page, abort, "Organization")
      await start.click({ timeout: LOOK_MS })
      await dialog
        .getByText(`Start ${known.enterpriseName}?`)
        .waitFor({ timeout: LOOK_MS })
      await dialog
        .locator(".enterprise-fingerprint", { hasText: known.fingerprint })
        .waitFor({ timeout: LOOK_MS })
      assert.equal((await organization.getEnterprise()).ofOne, true, "nothing joined yet")
      await dialog.getByRole("button", { name: "Start", exact: true }).click()
      await dialog.waitFor({ state: "detached", timeout: LOOK_MS })

      const started = await waitFor(
        () => organization.getEnterprise(),
        (status) => !status.ofOne,
        abort,
        "the gateway to hold the started enterprise's view",
      )
      assert.equal(started.enterpriseId, harness.enterprise)
      assert.equal(started.role, "admin", "who started it runs it")
      assert.equal(readFileSync(inviteFile, "utf8"), "", "a used invite is put away")
      assert.equal(await waits(), null, "nothing waits once the organization is in it")
      await start.waitFor({ state: "detached", timeout: LOOK_MS })
      await openSettings(page, abort, "Enterprise")
      await page
        .locator(settingsPanel)
        .locator(".enterprise-meta", { hasText: "Admin · Updated" })
        .waitFor({ timeout: LOOK_MS })
    } finally {
      rmSync(inviteFile, { force: true })
      session?.client.close()
      await opened.close()
    }
  },
)
