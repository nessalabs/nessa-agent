import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  ADDED_MODEL,
  addedModel,
  addedModelOverride,
  listedWhen,
  writeOverride,
} from "../pages/catalog-override.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "CATALOG-004",
    scenario: "override-model-ask-only",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const client = await people.owner.app()
    const baseline = (await client.calls.agents.list()).agents.find(
      (agent) => agent.agent === "codex",
    )
    assert.ok(
      baseline?.models.some((model) => model.approvalModes.length > 1),
      "a baseline Codex model offers more than Ask, so Ask only is the override's doing",
    )
    writeOverride(world.gateway.namespace, addedModelOverride())
    const listed = await listedWhen(
      client,
      (each) => addedModel(each) !== undefined,
      abort,
      "the override's model listed",
    )
    assert.deepEqual(
      addedModel(listed)?.model.approvalModes.map((mode) => mode.id),
      ["ask"],
    )
    for (const approvalMode of ["auto", "full"] as const) {
      await assert.rejects(
        newChat(client, { agent: "codex", model: ADDED_MODEL, approvalMode }),
        { code: "approval_mode_unavailable" },
      )
    }
  },
)
