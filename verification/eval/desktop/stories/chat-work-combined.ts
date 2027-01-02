import assert from "node:assert/strict"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import {
  chatThatSaysItsFolder,
  projectOf,
  repository,
} from "../../turns/chats-with-a-base.ts"
import { cardReads, undoTheMerge, workCardOf } from "../pages/work-card.ts"

export default story(
  {
    rule: "COMBINE-007",
    scenario: "one-press-in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, commit, remove } = repository(world.id)
    const inProject = (name: string) => join(folder, name)
    const reads = (name: string) => readFileSync(inProject(name), "utf8")
    try {
      const { folder: worktree } = await chatThatSaysItsFolder(
        client,
        claude,
        {
          projectId: await projectOf(client, folder),
          base: { branch: "main", ownCopy: true },
        },
        abort,
      )
      writeFileSync(join(worktree, "a.txt"), "the chat's\n")
      writeFileSync(join(worktree, "made.txt"), "the chat's\n")
      commit({ "a.txt": "somebody's\n" })

      const window = await people.owner.window("chromium")
      const page = window.page
      const card = await workCardOf(page, "Base eval", "where are you?")
      const button = (name: string) => card.getByRole("button", { name, exact: true })

      await claude.queueTurn({
        steps: [
          { do: "write", path: "a.txt", text: "both\n" },
          { do: "text", chunks: ["Both are in now."] },
          { do: "end" },
        ],
      })
      await button("Merge into main").click()
      await page.getByText("Both are in now.").waitFor()
      await cardReads(card, "Merged into main", abort)
      assert.equal(reads("a.txt"), "both\n")
      assert.equal(reads("made.txt"), "the chat's\n")

      await undoTheMerge(card)
      await button("Merge into main").waitFor()
      assert.equal(reads("a.txt"), "somebody's\n")
      assert.equal(existsSync(inProject("made.txt")), false)
      await button("Merge into main").click()
      await cardReads(card, "Merged into main", abort)
      assert.equal(reads("a.txt"), "both\n")
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
