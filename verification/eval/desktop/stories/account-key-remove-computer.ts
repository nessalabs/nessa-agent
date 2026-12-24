import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { press, withAccountKey } from "../account-key-gateway.ts"

const COMPUTER = "[data-account-key-computer]"
const STEP_MS = 20_000

export default story(
  {
    rule: "ACCOUNTKEY-016",
    scenario: "through-the-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) =>
    withAccountKey(
      context,
      async ({ code, newCode, owner, becomesAnotherComputer, inSettings }) => {
        const holding = async () =>
          (await owner().calls.cloud.listAccountKeyDevices()).devices
        const [first] = await holding()
        assert.ok(first?.thisDevice)
        await becomesAnotherComputer()
        assert.equal((await owner().calls.cloud.getAccountKeyStatus()).state, "missing")
        await owner().calls.cloud.recoverAccountKey(
          { recoveryCode: code },
          { requestId: "open" },
        )
        assert.equal((await holding()).length, 2)
        const second = await newCode()
        await inSettings(async (page) => {
          await press(page, "See all…")
          const old = page.locator(`${COMPUTER.slice(0, -1)}="${first.deviceId}"]`)
          await old.getByRole("button").click({ timeout: STEP_MS })
          const field = page.getByRole("dialog").getByRole("textbox")
          await field.fill(second)
          await press(page, "Remove")
          await page.getByRole("alert").waitFor({ timeout: STEP_MS })
          assert.equal((await holding()).length, 2, "a code not in place removes nobody")
          await field.fill(code)
          await press(page, "Remove")
          await waitFor(
            () => page.locator(COMPUTER).count(),
            (count) => count === 1,
            context.abort,
            "only this computer on the list",
          )
        })
        const left = await holding()
        assert.deepEqual(
          left.map(({ thisDevice }) => thisDevice),
          [true],
        )
        assert.notEqual(left[0]?.deviceId, first.deviceId)
      },
    ),
)
