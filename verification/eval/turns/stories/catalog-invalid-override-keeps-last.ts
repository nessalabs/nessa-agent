import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  addedModel,
  addedModelOverride,
  listedWhen,
  writeOverride,
} from "../pages/catalog-override.ts"

export default story(
  {
    rule: "CATALOG-005",
    scenario: "invalid-override-keeps-last",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const namespace = world.gateway.namespace
    const client = await people.owner.app()
    writeOverride(namespace, addedModelOverride())
    await listedWhen(
      client,
      (listed) => addedModel(listed) !== undefined,
      abort,
      "the valid override applied",
    )

    writeOverride(namespace, { ...addedModelOverride(), approvalModes: ["full"] })
    const refused = await listedWhen(
      client,
      (listed) => listed.catalog.overrideState === "invalid",
      abort,
      "the invalid override reported",
    )
    assert.match(refused.catalog.overrideProblem ?? "", /approvalModes/)
    assert.ok(addedModel(refused), "the last accepted override still holds")

    await world.server.restart()
    const restarted = await (await people.owner.connect({ app: true })).agents.list()
    assert.equal(restarted.catalog.overrideState, "invalid")
    assert.ok(addedModel(restarted), "the last accepted override holds across a restart")
  },
)
