import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, story, waitFor } from "../../src/index.ts"
import { press, rowSays, withAccountKey } from "../account-key-gateway.ts"

const NEW_CODE = '[data-setting="new-recovery-code"]'
const STEP_MS = 20_000

const typesCode = (page: Page, code: string) =>
  page.getByRole("dialog").getByRole("textbox").fill(code, { timeout: STEP_MS })

export default story(
  {
    rule: "ACCOUNTKEY-015",
    scenario: "through-the-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) =>
    withAccountKey(
      context,
      async ({ code, newCode, owner, keeps, forgets, inSettings }) => {
        const { abort } = context
        const switched = async (page: Page) => {
          await page.locator(NEW_CODE).waitFor({ state: "detached", timeout: STEP_MS })
          const status = await waitFor(
            () => owner().calls.cloud.getAccountKeyStatus(),
            ({ state }) => state === "ready",
            abort,
            "the new code to be in place",
          )
          assert.equal(status.newCodeWaiting, undefined)
        }
        const second = await newCode()
        await inSettings(async (page) => {
          await press(page, "Switch…")
          await typesCode(page, second)
          await press(page, "Switch")
          await page.getByRole("alert").waitFor({ timeout: STEP_MS })
          await typesCode(page, code)
          await press(page, "Switch")
          await switched(page)
        })

        const before = keeps()
        await newCode()
        await inSettings(async (page) => {
          await press(page, "Switch…")
          await press(page, "I lost it")
          await press(page, "Switch without it")
          await switched(page)
        })

        const saysTheyCanNot = (page: Page) =>
          rowSays(page, "Nessa can’t read them", abort)
        await forgets(before)
        assert.equal((await owner().calls.cloud.getAccountKeyStatus()).state, "replaced")
        await inSettings(saysTheyCanNot, (page) => press(page, "Yes, it was me"))
        assert.equal((await owner().calls.cloud.getAccountKeyStatus()).state, "ready")

        await forgets(before)
        await inSettings(saysTheyCanNot, async (page) => {
          await press(page, "No, take it back")
          await typesCode(page, second)
          await press(page, "Take it back")
          await page
            .locator("[data-account-key-replaced]")
            .waitFor({ state: "detached", timeout: STEP_MS })
        })
        assert.equal((await owner().calls.cloud.getAccountKeyStatus()).state, "ready")
      },
    ),
)
