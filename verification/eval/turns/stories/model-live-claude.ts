import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  assertClaudeControl,
  promptFrames,
  seedSelection,
  sendSelection,
} from "../pages/model-selection.ts"

export default story(
  {
    rule: "MODEL-030",
    scenario: "s4-native-applied",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async (context) => {
    const selection = await seedSelection(context, "claude", "claude")
    const window = await context.people.owner.window("chromium")
    try {
      await openChat(window.page, selection.conversationId)
      const view = await sendSelection(selection, window.page)
      await assertClaudeControl(selection)
      const prompts = await promptFrames(selection.source)
      assert.equal(prompts.length, 2)
      assert.equal(prompts[1].sessionId, prompts[0].sessionId)
      assert.equal(view.handoffs.length, 0)
      assert.equal(await window.page.locator(chat.handoffLine).count(), 0)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
