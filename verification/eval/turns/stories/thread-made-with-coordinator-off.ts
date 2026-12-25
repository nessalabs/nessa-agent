import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { makeChannel } from "../pages/channels.ts"
import { chat } from "../pages/chat.ts"
import { STEP_MS } from "../turns.ts"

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
      typeof quiet.coordinatorSessionId === "string" &&
        quiet.coordinatorSessionId.length > 0,
      "a channel made without a coordinator names no main chat to turn on",
    )
    await window.page.reload()
    await window.page
      .locator(".workspace-sidebar nav")
      .getByText(quiet.name, { exact: true })
      .first()
      .click({ timeout: STEP_MS })
    await window.page
      .locator(`${chat.focusedPane} ${chat.paneHome}`)
      .getByRole("textbox", { name: "Message" })
      .waitFor({ state: "visible", timeout: STEP_MS })
    await waitFor(
      () => window.page.locator('[data-list-group="coordinator"]').count(),
      (count) => count === 0,
      abort,
      "the project to stop listing its coordinator",
    )
    assert.deepEqual(window.errors(), [])
  },
)
