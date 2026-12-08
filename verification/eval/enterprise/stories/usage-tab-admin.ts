import assert from "node:assert/strict"
import { gateway, nessaClient, story } from "../../src/index.ts"
import { advanced, money, openUsage, until, usage } from "../usage-window.ts"

const day = (at: Date) => at.toISOString().slice(0, 10)

export default story(
  {
    rule: "USAGE-006",
    scenario: "admin-sees-tab",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people }) => {
    const admin = await people.owner.client()
    const { page } = await people.owner.window("chromium")
    await advanced(page)
    await openUsage(page)
    const cap = page.locator(usage.cap)
    await cap.waitFor({ timeout: 15_000 })
    assert.equal((await page.locator(usage.period).textContent())?.trim(), "This month")
    assert.equal(
      await page.getByText("Last month", { exact: true }).isVisible(),
      false,
      "the other periods stay folded under the period button",
    )
    const stamp = (await people.owner.request("/browser/check")).headers.get("date")
    assert.ok(stamp, "the gateway dates its answers")
    const now = new Date(Date.parse(stamp))
    const from = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), 1))
    const to = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() + 1, 1))
    const { budgetRefusal } = await nessaClient()
    const answer = await admin.usage
      .summary({ from: day(from), to: day(to), by: "organization" })
      .catch((error: unknown) => {
        if (budgetRefusal(error) === "budget_store_unavailable") return undefined
        throw error
      })
    if (answer === undefined) {
      await page
        .locator("#settings-panel")
        .getByRole("button", { name: "Try again" })
        .first()
        .waitFor({ timeout: 15_000 })
    } else {
      const shown = money.format(answer.total.costMicros / 1_000_000)
      await until(
        page,
        async () =>
          (await page.locator(usage.total).textContent())?.trim() === shown
            ? true
            : undefined,
        `the tab's total to read the gateway's ${shown}`,
      )
    }
  },
)
