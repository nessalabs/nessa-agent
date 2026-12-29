import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { keyRow, press, rowSays, withAccountKey } from "../account-key-gateway.ts"

const STEP_MS = 20_000

export default story(
  {
    rule: "ACCOUNTKEY-021",
    scenario: "through-the-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) =>
    withAccountKey(
      context,
      async ({ owner, keys, becomesAnotherComputer, inSettings }) => {
        const { abort } = context
        const isCopied = () =>
          waitFor(
            () => owner().cloud.getCopyStatus(),
            (status) => status.state === "up_to_date",
            abort,
            "the copies to be up to date",
          )
        await owner().artifacts.createBlank(
          { name: "plan.md", place: {} },
          { requestId: "plan" },
        )
        await inSettings(async (page) => {
          await page.getByRole("switch", { name: "Sync my artifacts" }).click()
          await page.locator("[data-account-key-only-you]").waitFor({ timeout: STEP_MS })
          const onlyMe = page.getByRole("radio", { name: "Only me" })
          assert.equal(await onlyMe.getAttribute("aria-checked"), "true")
          await page.getByRole("radio", { name: "Me and Nessa" }).click()
          assert.equal(keys.shared, undefined, "choosing makes nothing yet")
          await press(page, "Continue")
          await rowSays(page, "Nessa can open them too", abort)
        })
        assert.notEqual(keys.nessasLock, undefined)
        await isCopied()
        const version = keys.shared?.version

        await becomesAnotherComputer()
        const lost = await owner().cloud.getAccountKeyStatus()
        assert.deepEqual([lost.state, lost.nessaHelps], ["missing", true])
        await inSettings(async (page) => {
          await press(page, "Open them…")
          await press(page, "Open with Nessa")
          await rowSays(page, "Nessa can open them too", abort)
          await press(page, "See all…")
          await page.getByText("Let in by Nessa on").waitFor({ timeout: STEP_MS })
          await press(page, "Done")
          await page
            .locator(`${keyRow} [data-choice-trigger]`)
            .click({ timeout: STEP_MS })
          await page.getByRole("menuitemradio", { name: "Only me" }).click()
          await rowSays(page, "Nessa can’t read them", abort)
        })
        assert.equal(keys.shared?.version, version, "the same key opens everything")
        assert.equal(keys.artifactKeys.length, 1)
        assert.equal(keys.nessasLock, undefined)

        await becomesAnotherComputer()
        const alone = await owner().cloud.getAccountKeyStatus()
        assert.deepEqual([alone.state, alone.nessaHelps], ["missing", false])
        await assert.rejects(
          owner().cloud.recoverAccountKeyWithNessa({}, { requestId: "again" }),
          /nessa_cannot_help/,
        )
      },
      { offersHelp: true, makesKey: false },
    ),
)
