import assert from "node:assert/strict"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  advancedMode,
  gateway,
  mock,
  openSettingsTab,
  story,
  waitFor,
} from "../../src/index.ts"
import { settingsPanel } from "../../src/window-settings.ts"
import {
  chatThatSaysItsFolder,
  projectOf,
  repository,
} from "../../turns/chats-with-a-base.ts"

export default story(
  {
    rule: "WTLIST-005",
    scenario: "in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { folder, remove } = repository(world.id)
    const stands = (chat: string, wanted: string | undefined) =>
      waitFor(
        async () =>
          (await client.machines.listWorktrees()).items.find(
            (each) => each.sessionId === chat,
          )?.stands,
        (now) => now === wanted,
        abort,
        `the worktree to be ${wanted}`,
      )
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
      writeFileSync(join(deleted.folder, "a.txt"), "changed\n")
      writeFileSync(join(deleted.folder, "new.txt"), "new\n")
      await client.sessions.delete({ sessionId: deleted.sessionId })
      await stands(deleted.sessionId, "kept")

      const window = await people.owner.window("chromium")
      const page = window.page
      await advancedMode(page, abort)
      await openSettingsTab(page, abort, "Chat", "Worktrees")
      const panel = page.locator(settingsPanel)
      const inUse = panel.locator("[data-worktrees-used]")
      await inUse.waitFor()
      const kept = panel.locator(`[data-worktree-kept="${deleted.sessionId}"]`)
      await kept.getByText(/Its chat was deleted · \d/).waitFor()
      await inUse.getByText(/^1 worktree · \d/).waitFor()

      await kept.getByRole("button", { name: /^Remove / }).click()
      const gone = panel.locator(`[data-worktree-removed="${deleted.sessionId}"]`)
      await gone.waitFor()
      assert.equal(await kept.count(), 0)
      assert.equal(existsSync(deleted.folder), false)
      assert.equal(existsSync(used.folder), true)

      await gone.getByRole("button", { name: /^Bring back / }).click()
      await kept.waitFor()
      assert.equal(await gone.count(), 0)
      const read = (name: string) => readFileSync(join(deleted.folder, name), "utf8")
      assert.deepEqual([read("a.txt"), read("new.txt")], ["changed\n", "new\n"])
      await stands(deleted.sessionId, "kept")
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
