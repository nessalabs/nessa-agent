import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { fullAccessLeavesNothingRed } from "../pages/full-access-shade.ts"
import { createChatInWindow } from "../pages/workspace.ts"

export default story(
  {
    rule: "COMPOSER-003",
    scenario: "leaves-nothing-red-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const window = await people.owner.window("webkit")
    const page = window.page
    await createChatInWindow(
      page,
      client,
      world.agent("codex"),
      "open chat for the full access shade",
      "The composer is ready for a check.",
      abort,
    )
    const pane = page.locator("[data-pane-key][data-pane-focused]")
    await fullAccessLeavesNothingRed(page, pane.locator(".workspace-dock"), abort)
    assert.deepEqual(window.errors(), [])
  },
)
