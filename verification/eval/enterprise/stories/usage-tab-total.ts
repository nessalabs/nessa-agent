import { gateway, mock, story } from "../../src/index.ts"
import { advanced, money, openUsage, until, usage } from "../usage-window.ts"

const day = (at: Date) => at.toISOString().slice(0, 10)

export default story(
  {
    rule: "USAGE-005",
    scenario: "rows-as-answered",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ people, abort }) => {
    const admin = await people.owner.client()
    const { page } = await people.owner.window("chromium")
    await advanced(page, abort)
    await openUsage(page, abort)
    const total = page.locator(usage.total)
    await until(
      page,
      abort,
      async () => {
        const stamp = (await people.owner.request("/browser/check")).headers.get("date")
        if (stamp === null) throw new Error("the gateway does not date its answers")
        const now = new Date(Date.parse(stamp))
        const from = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), 1))
        const to = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() + 1, 1))
        const answer = await admin.usage.summary({
          from: day(from),
          to: day(to),
          by: "organization",
        })
        const shown = money.format(answer.total.costMicros / 1_000_000)
        return (await total.textContent())?.trim() === shown ? true : undefined
      },
      "the tab's total to read the gateway's usage.summary total for this month",
    )
  },
)
