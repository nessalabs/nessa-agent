import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  ADDED_MODEL,
  addedModel,
  addedModelOverride,
  listedWhen,
  writeOverride,
} from "../pages/catalog-override.ts"

export default story(
  {
    rule: "CATALOG-007",
    scenario: "override-adds-a-model",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const client = await people.owner.app()
    const before = await client.calls.agents.list()
    assert.equal(addedModel(before), undefined, `${ADDED_MODEL} is not in the baseline`)
    assert.equal(before.catalog.overrideState, "none")

    writeOverride(world.gateway.namespace, addedModelOverride())
    const after = await listedWhen(
      client,
      (listed) => addedModel(listed) !== undefined,
      abort,
      `${ADDED_MODEL} listed without a restart`,
    )
    assert.equal(after.gatewayEpoch, before.gatewayEpoch, "the gateway did not restart")
    assert.ok(after.snapshotId > before.snapshotId, "the change is a new snapshot")
    assert.equal(after.catalog.overrideState, "applied")
    assert.equal(addedModel(after)?.agent, "codex")
  },
)
