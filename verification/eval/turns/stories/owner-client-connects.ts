import assert from "node:assert/strict"
import type { ServerHealthResult } from "@nessa/client/internal"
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
      const health =
        (await client.calls.connection.getGatewayHealth()) as ServerHealthResult
      assert.equal(health.ok, true, JSON.stringify(health))
      assert.equal(health.runtimeStatus, "ready", JSON.stringify(health))
    }
    await ready()
    await world.server.restart()
    await ready()
  },
)
