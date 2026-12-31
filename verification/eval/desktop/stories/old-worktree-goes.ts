import assert from "node:assert/strict"
import {
  existsSync,
  lstatSync,
  lutimesSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs"
import { basename, join } from "node:path"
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

const DAY_MS = 24 * 60 * 60 * 1000

function ages(place: string, at: Date) {
  if (lstatSync(place).isDirectory())
    for (const name of readdirSync(place)) ages(join(place, name), at)
  lutimesSync(place, at, at)
}

function makeOld(folder: string, sessionId: string) {
  const at = new Date(Date.now() - 8 * DAY_MS)
  ages(folder, at)
  const file = join(folder, "../../records/kept", `${sessionId}.json`)
  const record = JSON.parse(readFileSync(file, "utf8"))
  assert.equal(basename(record.folder), sessionId)
  writeFileSync(file, JSON.stringify({ ...record, quiet_since_ms: at.getTime() }))
}

export default story(
  {
    rule: "WTCLEAR-005",
    scenario: "in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { folder, remove } = repository(world.id)
    const worktree = async (chat: string) =>
      (await client.machines.listWorktrees()).items.find(
        (each) => each.sessionId === chat,
      )
    try {
      const deleted = await chatThatSaysItsFolder(
        client,
        world.agent("claude"),
        {
          projectId: await projectOf(client, folder),
          base: { branch: "main", ownCopy: true },
        },
        abort,
      )
      writeFileSync(join(deleted.folder, "new.txt"), "new\n")
      await client.sessions.delete({ sessionId: deleted.sessionId })
      const kept = await waitFor(
        () => worktree(deleted.sessionId),
        (now) => now?.goesAtMs !== undefined,
        abort,
        "the worktree to get its day",
      )
      assert.ok(Math.abs((kept?.goesAtMs ?? 0) - Date.now() - 7 * DAY_MS) < DAY_MS)

      const window = await people.owner.window("chromium")
      const page = window.page
      await advancedMode(page, abort)
      await openSettingsTab(page, abort, "Chat", "Worktrees")
      const panel = page.locator(settingsPanel)
      const row = panel.locator(`[data-worktree-kept="${deleted.sessionId}"]`)
      await row.getByText(/Its chat was deleted · .* · goes after /).waitFor()
      const choice = panel.locator('[data-setting="clear-old-worktrees"] [role="switch"]')
      await choice.click()
      await row.getByText(/Its chat was deleted · [^·]*$/).waitFor()
      makeOld(deleted.folder, deleted.sessionId)
      await choice.click()
      await waitFor(
        async () => (await worktree(deleted.sessionId))?.stands,
        (now) => now === "removed",
        abort,
        "the old worktree to go",
      )
      assert.equal(existsSync(deleted.folder), false)

      await page.evaluate(() => globalThis.dispatchEvent(new Event("focus")))
      const gone = panel.locator(`[data-worktree-removed="${deleted.sessionId}"]`)
      await gone.getByRole("button", { name: /^Bring back / }).click()
      await row.waitFor()
      assert.equal(readFileSync(join(deleted.folder, "new.txt"), "utf8"), "new\n")
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
