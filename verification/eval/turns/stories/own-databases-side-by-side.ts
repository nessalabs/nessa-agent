import assert from "node:assert/strict"
import { readdirSync } from "node:fs"
import { gateway, mock, story } from "../../src/index.ts"
import { ordersInADatabase } from "../orders-in-a-database.ts"

export default story(
  {
    rule: "OWNDATA-005",
    scenario: "two-chats-side-by-side",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const orders = await ordersInADatabase(world.id, client, claude, abort)
    const { folder, statusIn } = orders
    try {
      const chats = [await orders.chat(), await orders.chat()]
      const statuses = ["paid", "sent"]
      for (const [at, { sessionId, folder: worktree }] of chats.entries()) {
        assert.notEqual(worktree, folder)
        assert.equal(statusIn(worktree), "new")
        await orders.agentMakesIt(sessionId, statuses[at]!)
      }
      assert.deepEqual(
        chats.map(({ folder: worktree }) => statusIn(worktree)),
        statuses,
      )
      assert.equal(statusIn(folder), "new")
      for (const { folder: worktree } of chats) {
        const left = readdirSync(worktree)
        assert.deepEqual(
          left.filter((name) => name.startsWith(".nessa-copying-")),
          [],
        )
      }
    } finally {
      orders.remove()
    }
  },
)
