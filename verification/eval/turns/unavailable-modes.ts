import assert from "node:assert/strict"
import { advancedMode, closeSettings } from "../src/index.ts"
import type { CheckContext, WindowEngine } from "../src/index.ts"
import { ACCESS_VALUES, chat, openChat } from "./pages/chat.ts"
import { seedConversation } from "./turns.ts"

export async function unavailableModesStayUnpicked(
  engine: WindowEngine,
  { world, people, abort }: CheckContext,
): Promise<void> {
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

  const window = await people.owner.window(engine)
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
}
