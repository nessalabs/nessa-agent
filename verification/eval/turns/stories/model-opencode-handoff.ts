import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { assertHandoff, seedSelection, sendSelection } from "../pages/model-selection.ts"

export default story(
  {
    rule: "MODEL-031",
    scenario: "s2-direct-handoff",
    needs: ["world.local", "agent.mock", "agent.mock.opencode", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { opencode: mock.opencode() } },
  },
  async (context) => {
    const selection = await seedSelection(context, "opencode", "opencode")
    const window = await context.people.owner.window("chromium")
    try {
      await openChat(window.page, selection.conversationId)
      const view = await sendSelection(selection, window.page)
      await assertHandoff(selection, window.page, view)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
