import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { sendAndExpectReply } from "../pages/workspace.ts"

export default story(
  {
    rule: "NATIVESMOKE-001",
    scenario: "desktop-window-mounts-and-completes-turn-with-zero-errors",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, agents, abort }) => {
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window

    await waitFor(
      () => page.locator("[data-workspace]").count(),
      (count) => count === 1,
      abort,
      "desktop workspace root to mount",
    )

    await sendAndExpectReply(
      page,
      agents.codex,
      "native smoke hello",
      "native smoke reply",
      abort,
    )

    assert.deepEqual(window.errors(), [])
  },
)
