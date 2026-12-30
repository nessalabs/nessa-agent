import assert from "node:assert/strict"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import {
  chatThatSaysItsFolder,
  projectOf,
  repository,
} from "../../turns/chats-with-a-base.ts"
import { cardReads, workCardOf } from "../pages/work-card.ts"

export default story(
  {
    rule: "WORKCARD-002",
    scenario: "added-in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { folder, remove } = repository(world.id)
    const inProject = (name: string) => join(folder, name)
    try {
      const { folder: worktree } = await chatThatSaysItsFolder(
        client,
        world.agent("claude"),
        {
          projectId: await projectOf(client, folder),
          base: { branch: "main", ownCopy: true },
        },
        abort,
      )
      writeFileSync(join(worktree, "a.txt"), "the chat's\n")
      writeFileSync(join(worktree, "made.txt"), "the chat's\n")

      const window = await people.owner.window("chromium")
      const page = window.page
      const card = await workCardOf(page, "Base eval", "where are you?")
      await cardReads(card, "2 files changed", abort)

      await card.getByRole("button", { name: /files changed/ }).click()
      const diff = page.locator('[data-changes-view][data-changes-mode="diff"]')
      await diff.getByText("made.txt").first().waitFor()
      await page.keyboard.press("Escape")
      await diff.waitFor({ state: "detached" })
      assert.equal(existsSync(inProject("made.txt")), false)

      await card.getByRole("button", { name: "Add to project" }).click()
      await cardReads(card, "Added to main", abort)
      assert.equal(readFileSync(inProject("made.txt"), "utf8"), "the chat's\n")
      assert.equal(readFileSync(inProject("a.txt"), "utf8"), "the chat's\n")

      await card.getByRole("button", { name: "Undo" }).click()
      await card.getByRole("button", { name: "Add to project" }).waitFor()
      await cardReads(card, "2 files changed", abort)
      assert.equal(existsSync(inProject("made.txt")), false)
      assert.equal(readFileSync(inProject("a.txt"), "utf8"), "second\n")

      await card.getByRole("button", { name: "Add to project" }).click()
      await cardReads(card, "Added to main", abort)
      assert.equal(readFileSync(inProject("made.txt"), "utf8"), "the chat's\n")
      await card.getByRole("button", { name: /Added to main/ }).click()
      await diff.getByText("made.txt").first().waitFor()
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
