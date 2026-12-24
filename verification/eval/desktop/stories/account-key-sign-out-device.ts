import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { press, withAccountKey } from "../account-key-gateway.ts"

const ROW = "[data-account-key-computer]"
const STEP_MS = 20_000

export default story(
  {
    rule: "ACCOUNTKEY-018",
    scenario: "through-the-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) =>
    withAccountKey(context, async ({ devices, owner, inSettings }) => {
      devices.signsInElsewhere("Pixel", "phone")
      const shown = (await owner().cloud.listAccountKeyDevices()).devices
      assert.deepEqual(
        shown.map(({ kind, opens, signedIn }) => ({ kind, opens, signedIn })),
        [
          { kind: "computer", opens: true, signedIn: true },
          { kind: "phone", opens: false, signedIn: true },
        ],
      )
      await inSettings(async (page) => {
        await press(page, "See all…")
        await page
          .getByRole("button", { name: "Remove Pixel" })
          .click({ timeout: STEP_MS })
        const dialog = page.getByRole("dialog", { name: "Remove Pixel?" })
        await dialog.waitFor({ timeout: STEP_MS })
        assert.equal(await dialog.getByRole("textbox").count(), 0, "it asks for no code")
        await press(page, "Remove")
        await waitFor(
          () => page.locator(ROW).count(),
          (count) => count === 1,
          context.abort,
          "only this computer on the list",
        )
      })
      assert.ok(!devices.names.includes("Pixel"), "its sign-in ended")
      assert.equal(devices.names.length, 1)
    }),
)
