import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import { ACCESS_VALUES, chat, openChat } from "../pages/chat.ts"
import { assertHandoff, seedSelection, sendSelection } from "../pages/model-selection.ts"

export default story(
  {
    rule: "MODEL-050",
    scenario: "full-to-ask-only-step-down",
    needs: ["world.local", "agent.mock", "agent.mock.opencode", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), opencode: mock.opencode() },
    },
  },
  async (context) => {
    const selection = await seedSelection(context, "codex", "opencode", "full")
    assert.deepEqual(
      selection.target.approvalModes.map((mode) => mode.id),
      ["ask"],
    )
    const window = await context.people.owner.window("chromium")
    const { page } = window
    try {
      await advancedMode(page, context.abort)
      await closeSettings(page, context.abort)
      const dock = await openChat(page, selection.conversationId)
      const shield = dock.locator(chat.accessShield)
      const shown = () => shield.getAttribute("data-access-mode")
      await waitFor(
        shown,
        (mode) => mode === ACCESS_VALUES.full,
        context.abort,
        "Full access",
      )
      const view = await sendSelection(selection, page)
      assert.equal(view.approvalMode, "ask")
      await assertHandoff(selection, page, view)
      await waitFor(
        shown,
        (mode) => mode === ACCESS_VALUES.ask,
        context.abort,
        "Ask for approval",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
