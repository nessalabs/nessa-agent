import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { makeChannel } from "../pages/channels.ts"

export default story(
  {
    rule: "THREAD-007",
    scenario: "made-with-coordinator-off",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const client = await people.owner.app()
    const window = await people.owner.window("chromium")
    const quiet = await makeChannel(
      window.page,
      client,
      { name: "eval-quiet-channel", coordinator: false },
      abort,
    )
    assert.equal(quiet.coordinatorOn, false)
    assert.ok(
      typeof quiet.coordinatorConversationId === "string" &&
        quiet.coordinatorConversationId.length > 0,
      "a channel made without a coordinator names no main chat to turn on",
    )
    assert.equal(await window.page.locator('[data-list-group="coordinator"]').count(), 0)
    assert.deepEqual(window.errors(), [])
  },
)
