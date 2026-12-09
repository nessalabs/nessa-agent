import assert from "node:assert/strict"
import {
  gateway,
  SANDBOX_RUNNERS_RECORD,
  story,
  type SandboxRunnerRow,
} from "../../src/index.ts"

export default story(
  {
    rule: "EVALWORLD-022",
    scenario: "root-sandbox-gateway-healthy",
    needs: ["world.sandbox.root", "records.read"],
    world: { gateway: gateway.sandbox() },
  },
  async ({ world }) => {
    const health = await world.records.last<{ status: number }>("gateway.health")
    assert.equal(health?.value.status, 200)
    const runners = await world.records.read<SandboxRunnerRow>(SANDBOX_RUNNERS_RECORD)
    assert.ok(Array.isArray(runners))
  },
)
