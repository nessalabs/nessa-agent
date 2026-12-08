import assert from "node:assert/strict"
import { advancedMode, gateway, story } from "../../src/index.ts"
import { openUsage, usage } from "../usage-window.ts"

export default story(
  {
    rule: "USAGE-006",
    scenario: "admin-sees-tab",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const { page } = await people.owner.window("chromium")
    await advancedMode(page, abort)
    await openUsage(page, abort)
    await page.locator(usage.cap).waitFor({ timeout: 15_000 })
    assert.equal((await page.locator(usage.period).textContent())?.trim(), "This month")
    const periods = page.getByRole("menuitemradio")
    assert.equal(
      await periods.count(),
      0,
      "the other periods stay folded under the period button",
    )
    await page.locator(usage.period).click()
    await page
      .getByRole("menuitemradio", { name: "Last month" })
      .waitFor({ timeout: 15_000 })
  },
)
