import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"

export default story(
  {
    rule: "EVALWORLD-001",
    scenario: "local-gateway-answers-health",
    needs: ["world.local", "records.read"],
    world: { gateway: gateway.local() },
  },
  async ({ world }) => {
    const health = await world.records.last<{ status: number }>("gateway.health")
    assert.equal(health?.value.status, 200)
  },
)
