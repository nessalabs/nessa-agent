import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "ACCESS-006",
    scenario: "full-on-every-claude-and-codex-model",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), codex: mock.codex() },
    },
  },
  async ({ people }) => {
    const client = await people.owner.app()
    const { items } = await client.agents.list()
    for (const agent of ["claude", "codex"]) {
      const models = items.find((item) => item.agent === agent)?.models ?? []
      assert.ok(models.length > 1, `${agent} lists its models`)
      for (const model of models) {
        const modes = model.approvalModes.map((mode) => mode.id)
        assert.ok(modes.includes("ask"), `${model.modelId} offers Ask`)
        assert.ok(modes.includes("full"), `${model.modelId} offers Full`)
      }
    }
  },
)
