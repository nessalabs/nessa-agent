import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"

export default story(
  {
    rule: "TURN-013",
    scenario: "owner-client-connects",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people }) => {
    const ready = async () => {
      const client = await people.owner.client()
      try {
        const health = await client.server.health()
        assert.equal(health.ok, true, JSON.stringify(health))
        assert.equal(health.runtimeStatus, "ready", JSON.stringify(health))
      } finally {
        client.close()
      }
    }
    await ready()
    await world.server.restart()
    await ready()
  },
)
