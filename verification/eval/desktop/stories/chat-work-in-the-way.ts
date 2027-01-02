import assert from "node:assert/strict"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  chatThatSaysItsFolder,
  projectOf,
  repository,
} from "../../turns/chats-with-a-base.ts"
import { cardReads, workCardOf } from "../pages/work-card.ts"

export default story(
  {
    rule: "WORKCARD-003",
    scenario: "in-the-way-in-the-window",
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
      writeFileSync(inProject("a.txt"), "mine\n")

      const window = await people.owner.window("chromium")
      const card = await workCardOf(window.page, "Base eval", "where are you?")
      const add = card.getByRole("button", { name: "Merge into main" })
      const isFocused = (button: Locator) =>
        waitFor(
          () => button.evaluate((each) => each === document.activeElement),
          Boolean,
          AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
          "the focus to be on the button",
        )
      await add.focus()
      await window.page.keyboard.press("Enter")
      await cardReads(card, "Files with open edits are in the way", abort)
      await cardReads(card, "a.txt", abort)
      await isFocused(add)
      assert.equal(readFileSync(inProject("a.txt"), "utf8"), "mine\n")
      assert.equal(existsSync(inProject("made.txt")), false)

      writeFileSync(inProject("a.txt"), "second\n")
      await window.page.keyboard.press("Enter")
      await cardReads(card, "Merged into main", abort)
      await isFocused(card.getByRole("button", { name: "Merged" }))
      assert.equal((await card.innerText()).includes("in the way"), false)
      assert.equal(readFileSync(inProject("a.txt"), "utf8"), "the chat's\n")
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
