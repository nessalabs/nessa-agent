import assert from "node:assert/strict"
import {
  advancedMode,
  gateway,
  mock,
  openSettingsTab,
  story,
  waitFor,
} from "../../src/index.ts"
import { settingsPanel } from "../../src/window-settings.ts"

export default story(
  {
    rule: "SHAREDISK-006",
    scenario: "the-switch-in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const shares = async () => {
      const client = await people.owner.app()
      return (await client.machines.getWorktreeSettings()).shareDiskSpace
    }
    const settles = (wanted: boolean, what: string) =>
      waitFor(shares, (now) => now === wanted, abort, what)
    assert.equal(await shares(), true)

    const window = await people.owner.window("chromium")
    const page = window.page
    await openSettingsTab(page, abort, "Chat", "Replies")
    const row = page.locator(`${settingsPanel} [data-setting="share-disk-space"]`)
    assert.equal(await row.count(), 0)

    await advancedMode(page, abort)
    await openSettingsTab(page, abort, "Chat", "Worktrees")
    const control = row.locator('[role="switch"]')
    await waitFor(
      () => control.getAttribute("aria-checked"),
      (checked) => checked === "true",
      abort,
      "the switch to show that sharing is on",
    )
    await control.click()
    await settles(false, "the switch to turn sharing off")
    assert.equal(await control.getAttribute("aria-checked"), "false")
    assert.deepEqual(window.errors(), [])

    await world.server.restart()
    await settles(false, "the choice to outlive a restart")
  },
)
