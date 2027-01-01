import assert from "node:assert/strict"
import { existsSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  advancedMode,
  gateway,
  mock,
  openSettingsTab,
  story,
  waitFor,
} from "../../src/index.ts"
import { closeSettings, settingsPanel } from "../../src/window-settings.ts"
import {
  chatThatSaysItsFolder,
  projectOf,
  repository,
} from "../../turns/chats-with-a-base.ts"

export default story(
  {
    rule: "PROJWT-003",
    scenario: "in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { folder, remove } = repository(world.id)
    const branchOf = async (chat: string) => {
      const { items } = await client.machines.listWorktrees()
      const found = items.find((each) => each.sessionId === chat)
      assert.ok(found)
      return found.branch
    }
    try {
      const projectId = await projectOf(client, folder)
      const chat = () =>
        chatThatSaysItsFolder(
          client,
          world.agent("claude"),
          { projectId, base: { branch: "main", ownCopy: true } },
          abort,
        )
      const used = await chat()
      const deleted = await chat()
      writeFileSync(join(deleted.folder, "new.txt"), "new\n")
      await client.sessions.delete({ sessionId: deleted.sessionId })
      await waitFor(
        async () =>
          (await client.machines.listWorktrees()).items.find(
            (each) => each.sessionId === deleted.sessionId,
          )?.stands,
        (stands) => stands === "kept",
        abort,
        "the worktree to be kept",
      )

      const window = await people.owner.window("chromium")
      const { page } = window
      await advancedMode(page, abort)
      await openSettingsTab(page, abort, "Advanced", "Mode")
      await page.locator(`${settingsPanel} [data-feature-preset] button`).click()
      await page.getByRole("menuitemradio", { name: "Coding", exact: true }).click()
      await closeSettings(page, abort)

      const opener = page.locator(`[data-channel-settings-open="${projectId}"]`).first()
      await opener.focus()
      await page.keyboard.press("Enter")
      const sheet = page.locator("[data-channel-settings]")
      await sheet.locator('[data-channel-settings-tab="worktrees"]').click()

      const branch = await branchOf(deleted.sessionId)
      const kept = sheet.locator(`[data-worktree-kept="${deleted.sessionId}"]`)
      await kept.getByText(branch).waitFor()
      await kept.getByRole("button", { name: `Remove ${branch}` }).click()
      const gone = sheet.locator(`[data-worktree-removed="${deleted.sessionId}"]`)
      await gone.getByRole("button", { name: `Bring back ${branch}` }).click()
      await kept.waitFor()
      assert.equal(existsSync(join(deleted.folder, "new.txt")), true)

      const inUse = sheet.locator(`[data-worktree-used="${used.sessionId}"]`)
      await inUse.getByText(await branchOf(used.sessionId)).waitFor()
      await inUse.getByText(/ · \d+ MB/).waitFor()
      await inUse.click({ position: { x: 300, y: 8 } })
      await sheet.waitFor({ state: "detached" })
      await page
        .locator(`[data-pane-focused][data-pane-key$="${used.sessionId}"]`)
        .waitFor()
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
