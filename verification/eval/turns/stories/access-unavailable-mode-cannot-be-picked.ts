import assert from "node:assert/strict"
import { advancedMode, closeSettings, gateway, mock, story } from "../../src/index.ts"
import { ACCESS_VALUES, chat, openChat } from "../pages/chat.ts"
import { seedConversation } from "../turns.ts"

export default story(
  {
    rule: "ACCESS-002",
    scenario: "unavailable-mode-cannot-be-picked",
    needs: ["world.local", "agent.mock", "agent.mock.opencode", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { opencode: mock.opencode() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const opencode = world.agent("opencode")
    const { conversationId } = await seedConversation(
      client,
      (turn) => opencode.queueTurn(turn),
      "opencode",
      "seed a chat that only asks",
      abort,
      "ask",
    )
    const view = await client.sessions.get({ sessionId: conversationId })
    assert.deepEqual(
      view.approvalModes.map((mode) => mode.id),
      ["ask"],
    )

    const window = await people.owner.window("chromium")
    try {
      await advancedMode(window.page, abort)
      await closeSettings(window.page, abort)
      const dock = await openChat(window.page, conversationId)
      const shield = dock.locator(chat.accessShield)
      await shield.click({ timeout: 5_000 })
      const menu = window.page.locator(chat.accessMenu)
      await menu.waitFor({ state: "visible", timeout: 5_000 })
      const rows = await menu
        .getByRole("menuitemradio")
        .evaluateAll((items) =>
          items.map((item) => [
            item.textContent,
            item.getAttribute("aria-disabled") === "true",
          ]),
        )
      assert.deepEqual(rows, [
        ["Ask for approval", false],
        ["Auto approvalNot on this model", true],
        ["Full accessNot on this model", true],
      ])
      await window.page.keyboard.press("End")
      await window.page.keyboard.press("Enter")
      await menu.waitFor({ state: "hidden", timeout: 5_000 })

      const after = await client.sessions.get({ sessionId: conversationId })
      assert.equal(after.approvalMode, "ask")
      assert.deepEqual(after.approvalModeChange, view.approvalModeChange)
      assert.equal(await shield.getAttribute("data-access-mode"), ACCESS_VALUES.ask)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
