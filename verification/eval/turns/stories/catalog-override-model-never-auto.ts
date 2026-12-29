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
    scenario: "override-model-never-auto",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const client = await people.owner.app()
    const baseline = (await client.agents.list()).items.find(
      (agent) => agent.agent === "codex",
    )
    assert.ok(
      baseline?.models.some((model) =>
        model.approvalModes.some((mode) => mode.id === "ask"),
      ),
      "a baseline Codex model is listed",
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
      ["ask", "full"],
    )
    await assert.rejects(
      newChat(client, { agent: "codex", model: ADDED_MODEL, approvalMode: "auto" }),
      { code: "approval_mode_unavailable" },
    )
  },
)
