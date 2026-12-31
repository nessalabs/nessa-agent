import assert from "node:assert/strict"
import { postgresUrl } from "../../src/gateway-env.ts"
import { gateway, mock, story } from "../../src/index.ts"
import { ordersOnAServer } from "../orders-on-a-server.ts"

export default story(
  {
    rule: "SERVERDATA-006",
    scenario: "two-chats-side-by-side",
    needs: ["world.local", "world.postgres", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const server = postgresUrl(process.env)
    assert.ok(server, "a Postgres URL is set")
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const orders = await ordersOnAServer(world.id, server, client, claude, abort)
    const { folder, database, names, statusIn } = orders
    try {
      const chats = [await orders.chat(), await orders.chat()]
      const statuses = ["paid", "sent"]
      for (const [at, { sessionId, folder: worktree }] of chats.entries()) {
        assert.notEqual(worktree, folder)
        assert.equal(statusIn(worktree), "new")
        await orders.agentMakesIt(sessionId, statuses[at]!)
      }
      assert.deepEqual(
        chats.map((chat) => statusIn(chat.folder)),
        statuses,
      )
      assert.equal(statusIn(folder), "new")
      assert.equal(names().length, 3)
      const { copies, items } = await client.databases.list({
        sessionId: chats[0]!.sessionId,
      })
      assert.equal(copies?.items.length, 1)
      assert.match(copies.items[0]!.path, new RegExp(`/${database}$`))
      assert.equal(copies.items[0]!.missing, undefined)
      const named = copies.items[0]!.name
      assert.ok(named !== undefined && named !== database && names().includes(named))
      assert.deepEqual(
        items.map(({ name }) => name),
        [named],
      )
    } finally {
      orders.remove()
    }
  },
)
