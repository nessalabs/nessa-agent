import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { startPersonalCloud } from "../personal-cloud.ts"
import { walkThroughSignIn } from "../sign-in-answer.ts"

const PASSPHRASE = "eval sync window passphrase"
const STEP_MS = 20_000

export default story(
  {
    rule: "CLOUDUI-014",
    scenario: "turned-on-in-the-window",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPersonalCloud()
    const within = () => AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)])
    try {
      const config = cloud.writeConfig(world.server.directory)
      await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
      const owner = await people.owner.app()
      await owner.calls.account.createVault({ passphrase: PASSPHRASE })
      const { signIn } = await owner.calls.cloud.signIn()
      assert.ok(signIn?.url !== undefined)
      await walkThroughSignIn(signIn.url)
      await waitFor(
        () => owner.calls.cloud.getStatus(),
        (status) => status.state === "connected",
        within(),
        "the pretend Nessa Cloud to be connected",
      )
      const settles = (state: string) =>
        waitFor(
          () => owner.calls.cloud.getCopyStatus(),
          (status) => status.state === state,
          within(),
          `the copies to be ${state}`,
        )

      const { page, errors, close } = await people.owner.window("chromium", {
        host: "desktop",
      })
      try {
        await page.exposeFunction(
          "__NESSA_VAULT_COMMAND",
          async ({ operation, code = "" }: { operation: string; code?: string }) => {
            if (operation === "makeRecoveryCode")
              return {
                ok: true,
                made: await owner.calls.account.createVaultRecoveryCode(),
              }
            const status =
              operation === "confirmRecoveryCode"
                ? owner.calls.account.confirmVaultRecoveryCode({ code })
                : owner.calls.account.getVaultStatus()
            return { ok: true, status: await status }
          },
        )
        await openSettingsTab(page, abort, "Connections", "Accounts")
        const sync = page.getByRole("switch", { name: "Sync my artifacts" })
        const shows = (on: boolean) =>
          waitFor(
            () => sync.isChecked(),
            (checked) => checked === on,
            within(),
            `the switch to be ${on ? "on" : "off"}`,
          )
        const press = (name: string) =>
          page.getByRole("button", { name, exact: true }).click({ timeout: STEP_MS })

        await sync.waitFor({ timeout: STEP_MS })
        assert.equal(await sync.isChecked(), false)
        await sync.click()
        const shown = page.locator("[data-recovery-code]")
        const code = await shown.innerText({ timeout: STEP_MS })
        assert.equal((await owner.calls.cloud.getCopyStatus()).state, "off")
        assert.ok(!cloud.copies.calls.some((call) => call.startsWith("POST")))
        await press("I’ve saved it")
        await page.getByRole("dialog").getByRole("textbox").fill(code)
        await press("Confirm")
        await shows(true)
        await settles("up_to_date")
        assert.equal((await owner.calls.cloud.getAccountKeyStatus()).state, "ready")
        assert.ok(cloud.copies.isOpen)

        await page.reload()
        await openSettingsTab(page, abort, "Connections", "Accounts")
        await shows(true)
        await sync.click()
        await shows(false)
        await settles("off")
        assert.ok(!cloud.copies.isOpen)
        assert.deepEqual(errors(), [])
      } finally {
        await close()
      }
    } finally {
      await cloud.close()
    }
  },
)
