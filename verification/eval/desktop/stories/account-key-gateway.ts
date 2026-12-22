import assert from "node:assert/strict"
import { readdirSync, rmSync } from "node:fs"
import { join } from "node:path"
import type { Page } from "playwright"
import { gateway, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { pretendAccountCloud } from "../pretend-account-cloud.ts"

const PASSPHRASE = "eval account key window passphrase"
const ROW = '[data-setting="who-can-unlock"]'
const STEP_MS = 20_000

async function rowSays(page: Page, words: string, abort: AbortSignal) {
  await waitFor(
    () => page.locator(ROW).innerText(),
    (text) => text.includes(words),
    AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
    `the row says ${words}`,
  )
}

const press = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true }).click({ timeout: STEP_MS })

async function choose(page: Page, name: string) {
  await page.locator(`${ROW} [data-choice-trigger]`).click({ timeout: STEP_MS })
  await page.getByRole("menuitemradio", { name }).click({ timeout: STEP_MS })
}

export default story(
  {
    rule: "ACCOUNTKEY-010",
    scenario: "through-the-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const cloud = await pretendAccountCloud(world.server.directory)
    const restarted = async () => {
      await world.server.restart({ env: { NESSA_CLOUD_APP: cloud.config } })
      return people.owner.client()
    }
    try {
      let owner = await restarted()
      await owner.vault.setup(PASSPHRASE)
      const { signIn } = await owner.nessaCloud.signIn()
      assert.ok(signIn?.url !== undefined)
      assert.equal((await fetch(signIn.url)).status, 200)
      await waitFor(
        () => owner.nessaCloud.status(),
        (status) => status.state === "connected",
        abort,
        "the pretend Nessa Cloud to be connected",
      )
      const { code } = await owner.vault.makeRecoveryCode()
      await owner.vault.confirmRecoveryCode(code)
      await owner.accountKey.create({ requestId: "make" })
      await owner.vault.lock()
      for (const entry of readdirSync(world.server.directory, {
        recursive: true,
        encoding: "utf8",
      }))
        if (entry.includes("account-key.db"))
          rmSync(join(world.server.directory, entry), { force: true })
      owner = await restarted()
      await owner.vault.unlock(PASSPHRASE)

      const { page, errors, close } = await people.owner.window("chromium", {
        host: "desktop",
      })
      try {
        await openSettingsTab(page, abort, "Connections", "Accounts")
        await rowSays(page, "locked on this computer", abort)
        await press(page, "Open them…")
        await press(page, "Use recovery code")
        await page.getByRole("dialog").getByRole("textbox").fill(code)
        await press(page, "Open")
        await rowSays(page, "Nessa can’t read them", abort)
        await choose(page, "Me and Nessa")
        await press(page, "Allow")
        await rowSays(page, "Our servers can unlock them", abort)
        assert.equal((await owner.accountKey.status()).serverAccess, true)
        await choose(page, "Only me")
        await rowSays(page, "Nessa can’t read them", abort)
        assert.equal((await owner.accountKey.status()).serverAccess, false)
        assert.deepEqual(errors(), [])
      } finally {
        await close()
      }
    } finally {
      await cloud.close()
    }
  },
)
