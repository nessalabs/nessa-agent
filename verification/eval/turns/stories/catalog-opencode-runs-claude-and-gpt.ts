import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { chat, openChat, pickModel } from "../pages/chat.ts"
import {
  completedSelection,
  queueModelReply,
  seedSelection,
} from "../pages/model-selection.ts"
import { sendFromDock } from "../turns.ts"

export default story(
  {
    rule: "CATALOG-039",
    scenario: "opencode-chat-runs-claude-then-gpt",
    needs: ["world.local", "agent.mock", "agent.mock.opencode", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { opencode: mock.opencode() } },
  },
  async (context) => {
    const selection = await seedSelection(context, "opencode", "opencode")
    const { client, sessionId, source } = selection
    const { items } = await client.agents.list()
    const models = items.find((entry) => entry.agent === "opencode")?.models ?? []
    const window = await context.people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, sessionId)
      for (const modelId of ["opencode/claude-opus-5-5", "opencode/gpt-6.1-sol"]) {
        const model = models.find((entry) => entry.modelId === modelId)
        assert.ok(model, `${modelId} is offered`)
        assert.deepEqual(
          model.approvalModes.map((mode) => mode.id),
          ["ask", "full"],
        )
        await pickModel(window.page, dock, model.displayName)
        await queueModelReply(source)
        const prompt = `Answer on ${model.displayName}`
        const seen = await sendFromDock(client, sessionId, dock, prompt)
        await completedSelection(selection, window.page, prompt, seen, modelId)
      }
      assert.equal(await window.page.locator(chat.focusedPane).count(), 1)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
