import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { press, rowSays, withAccountKey } from "../account-key-gateway.ts"

const STEP_MS = 20_000

export default story(
  {
    rule: "ACCOUNTKEY-020",
    scenario: "through-the-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) =>
    withAccountKey(
      context,
      async ({ owner, keys, copies, becomesAnotherComputer, inSettings }) => {
        const { abort } = context
        const copied = (state: string) =>
          waitFor(
            () => owner().cloud.getCopyStatus(),
            (status) => status.state === state,
            abort,
            `the copies to be ${state}`,
          )
        await owner().artifacts.createBlank(
          { name: "plan.md", place: {} },
          { requestId: "plan" },
        )
        await owner().cloud.setCopy({ on: true }, { requestId: "sync" })
        await copied("up_to_date")
        assert.equal(copies.isOpen, true)
        assert.equal(keys.artifactKeys.length, 1)
        const old = keys.shared?.version ?? 0

        const theyAreStillThere = copies.leftByALostComputer()
        await becomesAnotherComputer()
        theyAreStillThere()
        assert.equal((await owner().cloud.getAccountKeyStatus()).state, "missing")
        assert.equal(copies.isOpen, true)
        assert.notEqual(copies.held, "")
        const answersVault = async (page: Page) => {
          await page.exposeFunction(
            "__NESSA_VAULT_COMMAND",
            async ({ operation, code = "" }: { operation: string; code?: string }) => {
              if (operation === "makeRecoveryCode")
                return {
                  ok: true,
                  made: await owner().account.createVaultRecoveryCode(),
                }
              const status =
                operation === "confirmRecoveryCode"
                  ? owner().account.confirmVaultRecoveryCode({ code })
                  : owner().account.getVaultStatus()
              return { ok: true, status: await status }
            },
          )
        }
        await inSettings(async (page) => {
          await press(page, "Open them…")
          await press(page, "Use recovery code")
          await press(page, "I lost it")
          await page
            .locator('[data-account-key-opening="lost"]')
            .waitFor({ timeout: STEP_MS })
          await page.keyboard.press("Enter")
          assert.equal(keys.shared?.version, old, "typing on starts nothing over")
          await page
            .locator('[data-account-key-opening="lost"]')
            .waitFor({ timeout: STEP_MS })
          await press(page, "Delete and start over")
          const shown = page.locator("[data-recovery-code]")
          const code = await shown.innerText({ timeout: STEP_MS })
          assert.equal(keys.shared?.version, old, "nothing is deleted without a code")
          assert.equal(keys.artifactKeys.length, 1)
          await press(page, "I’ve saved it")
          await page.getByRole("dialog").getByRole("textbox").fill(code)
          await press(page, "Confirm")
          await rowSays(page, "Nessa can’t read them", abort)
        }, answersVault)

        assert.equal((await owner().cloud.getAccountKeyStatus()).state, "ready")
        assert.equal(keys.shared?.version, old + 1)
        assert.equal(copies.isOpen, false)
        assert.equal(copies.held, "")
        assert.equal(keys.artifactKeys.length, 0)
        assert.equal((await owner().cloud.listAccountKeyDevices()).items.length, 1)
      },
    ),
)
