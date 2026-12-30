import assert from "node:assert/strict"
import { mkdtempSync, realpathSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { advancedMode, gateway, mock, story } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { projectOf, repository } from "../../turns/chats-with-a-base.ts"
import { chooseOwnWorktree, newChatIn, placeOf, placeReads } from "../pages/base.ts"

export default story(
  {
    rule: "BASECHOICE-001",
    scenario: "offered-for-a-repository-in-advanced",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const made = repository(world.id)
    const plain = realpathSync(mkdtempSync(join(tmpdir(), "nessa-eval-plain-")))
    try {
      await projectOf(client, made.folder, "With Git")
      await projectOf(client, plain, "Without Git")
      const window = await people.owner.window("chromium")
      const page = window.page

      const reads = () => page.waitForTimeout(1_000)
      const simple = await newChatIn(page, "With Git")
      await reads()
      assert.equal(await placeOf(simple).count(), 0, "Simple mode shows no place")

      await advancedMode(page, abort)
      await closeSettings(page, abort)
      const without = await newChatIn(page, "Without Git")
      await reads()
      assert.equal(await placeOf(without).count(), 0, "no place without a repository")

      const chat = await newChatIn(page, "With Git")
      await placeReads(chat, "Project folder, on main", abort)
      await chooseOwnWorktree(page, chat)
      await placeReads(chat, "Own worktree, from main", abort)
      assert.deepEqual(window.errors(), [])
    } finally {
      made.remove()
      rmSync(plain, { recursive: true, force: true })
    }
  },
)
