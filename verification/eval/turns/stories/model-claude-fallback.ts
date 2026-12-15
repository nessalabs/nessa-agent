import assert from "node:assert/strict"
import { rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import {
  assertClaudeControl,
  assertHandoff,
  seedSelection,
  sendSelection,
} from "../pages/model-selection.ts"
import { agentControlDir } from "../turns.ts"

export default story(
  {
    rule: "MODEL-032",
    scenario: "s10-recover-prior-fallback",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async (context) => {
    assert.ok(context.world.gateway)
    const fault = join(
      agentControlDir(context.world.gateway.namespace, "claude"),
      "model",
    )
    const selection = await seedSelection(context, "claude", "claude")
    const window = await context.people.owner.window("chromium")
    try {
      await openChat(window.page, selection.conversationId)
      writeFileSync(fault, "")
      const view = await sendSelection(selection, window.page)
      await assertClaudeControl(selection)
      await assertHandoff(selection, window.page, view)
      assert.deepEqual(window.errors(), [])
    } finally {
      rmSync(fault, { force: true })
      await window.close()
    }
  },
)
