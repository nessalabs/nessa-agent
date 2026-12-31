import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { ordersInADatabase } from "../orders-in-a-database.ts"

export default story(
  {
    rule: "OWNDATA-009",
    scenario: "set-back-through-the-gateway",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const orders = await ordersInADatabase(world.id, client, claude, abort)
    const { folder, statusIn } = orders
    try {
      const [one, other] = [await orders.chat(), await orders.chat()]
      await orders.agentMakesIt(one.sessionId, "paid")
      await orders.agentMakesIt(other.sessionId, "sent")
      orders.project.exec("update orders set status = 'packed' where id = 1")
      const { copies } = await client.databases.list({ sessionId: one.sessionId })
      assert.deepEqual(copies, {
        items: [{ path: "dev.db", source: "dev.db", canSetBack: true }],
        hasMore: false,
      })
      const setBack = (path: string, replaces = true) =>
        client.databases.setBack({ sessionId: one.sessionId, path, replaces })
      await setBack("dev.db")
      assert.deepEqual([one.folder, other.folder, folder].map(statusIn), [
        "packed",
        "sent",
        "packed",
      ])
      await assert.rejects(setBack("other.db"), /database_copy_not_found|no copy/i)
      await orders.agentMakesIt(one.sessionId, "paid")
      assert.deepEqual([one.folder, folder].map(statusIn), ["paid", "packed"])
    } finally {
      orders.remove()
    }
  },
)
