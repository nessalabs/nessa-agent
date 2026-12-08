import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"

export default story(
  {
    rule: "EVALWORLD-018",
    scenario: "postgres-gateway-healthy",
    needs: ["world.postgres", "records.read"],
    world: { gateway: gateway.postgres() },
  },
  async ({ world }) => {
    const health = await world.records.last<{ status: number }>("gateway.health")
    assert.equal(health?.value.status, 200)
    const checked = await world.server.run(["deployment", "check"])
    assert.equal(checked.status, 0)
  },
)
