import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { assertHandoff, seedSelection, sendSelection } from "../pages/model-selection.ts"

function onlyOffers(modelId: string, name: string): string {
  return JSON.stringify({
    codex: {
      configOptions: [
        {
          id: "model",
          type: "select",
          currentValue: modelId,
          options: [{ value: modelId, name }],
        },
      ],
    },
  })
}

export default story(
  {
    rule: "MODEL-031",
    scenario: "s2-direct-handoff",
    needs: ["world.local", "agent.mock", "catalog.modelChoices", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (context) => {
    const { world, people } = context
    const before = await seedSelection(context, "codex", "codex")
    const { modelId, displayName } = before.target
    await world.server.restart({
      env: { NESSA_EVAL_MODEL_CHOICES: onlyOffers(modelId, displayName) },
    })
    const client = await people.owner.app()
    const { items: agents } = await client.agents.list()
    const offered = agents.find(({ agent }) => agent === "codex")?.models
    assert.deepEqual(
      offered?.map((model) => model.modelId),
      [modelId],
      "the chat's own model is no longer offered",
    )
    const selection = { ...before, client }
    const window = await people.owner.window("chromium")
    try {
      await openChat(window.page, selection.sessionId)
      const view = await sendSelection(selection, window.page)
      await assertHandoff(selection, window.page, view)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
