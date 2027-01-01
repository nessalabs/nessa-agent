import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { jumpRestsAboveComposer } from "../pages/transcript.ts"
import { createChatInWindow } from "../pages/workspace.ts"

export default story(
  {
    rule: "LONGCHAT-002",
    scenario: "jump-rests-above-composer-webkit",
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
      "open a long chat for the jump button",
      Array(400).fill("A long reply fills more than the pane.").join(" "),
      abort,
    )
    const pane = page.locator("[data-pane-key][data-pane-focused]")
    await jumpRestsAboveComposer(pane, abort)
    assert.deepEqual(window.errors(), [])
  },
)
