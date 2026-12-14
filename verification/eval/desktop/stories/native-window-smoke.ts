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

    await page.keyboard.press("ControlOrMeta+KeyJ")
    const terminalPane = page.locator(
      ".workspace-terminal-pane[data-pane-key][data-pane-focused]",
    )
    const terminalGrid = terminalPane.locator('[data-slot="terminal-grid"]')
    await waitFor(
      () => terminalGrid.count(),
      (count) => count > 0,
      abort,
      "ControlOrMeta+KeyJ to open a shell pane",
    )
    await waitFor(
      async () =>
        terminalGrid
          .locator('[data-slot="terminal-row"]')
          .evaluateAll((rows) => rows.map((row) => (row.textContent ?? "").trim())),
      (rows) => rows.some((row) => row.length > 0),
      abort,
      "opened shell pane to render its prompt",
    )
    await terminalPane.getByRole("button", { name: "End Terminal" }).click()
    await waitFor(
      () => terminalPane.count(),
      (count) => count === 0,
      abort,
      "ending smoke terminal to close its pane",
    )

    assert.deepEqual(window.errors(), [])
  },
)
