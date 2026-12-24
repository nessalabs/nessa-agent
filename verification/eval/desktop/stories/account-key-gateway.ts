import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, story } from "../../src/index.ts"
import { keyRow, press, rowSays, withAccountKey } from "../account-key-gateway.ts"

const STEP_MS = 20_000

async function choose(page: Page, name: string) {
  await page.locator(`${keyRow} [data-choice-trigger]`).click({ timeout: STEP_MS })
  await page.getByRole("menuitemradio", { name }).click({ timeout: STEP_MS })
}

export default story(
  {
    rule: "ACCOUNTKEY-010",
    scenario: "through-the-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) =>
    withAccountKey(context, async ({ code, owner, forgets, inSettings }) => {
      const { abort } = context
      await forgets()
      await inSettings(async (page) => {
        await rowSays(page, "locked on this computer", abort)
        await press(page, "Open them…")
        await press(page, "Use recovery code")
        await page.getByRole("dialog").getByRole("textbox").fill(code)
        await press(page, "Open")
        await rowSays(page, "Nessa can’t read them", abort)
        await choose(page, "Me and Nessa")
        await press(page, "Allow")
        await rowSays(page, "Our servers can unlock them", abort)
        assert.equal((await owner().calls.cloud.getAccountKeyStatus()).serverAccess, true)
        await choose(page, "Only me")
        await rowSays(page, "Nessa can’t read them", abort)
        assert.equal(
          (await owner().calls.cloud.getAccountKeyStatus()).serverAccess,
          false,
        )
      })
    }),
)
