import assert from "node:assert/strict"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { projectOf, repository } from "../../turns/chats-with-a-base.ts"
import { folderOfTheNewChat, newChatIn, placeOf } from "../pages/base.ts"
import { cardReads, workCardIn } from "../pages/work-card.ts"

export default story(
  {
    rule: "BASECHOICE-006",
    scenario: "simple-mode-in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)
    try {
      await projectOf(client, folder)
      const window = await people.owner.window("chromium")
      const chat = await newChatIn(window.page, "Base eval")
      const send = async (text: string) => {
        await claude.queueTurn({
          steps: [{ do: "text", chunks: ["cwd=${session.cwd}"] }, { do: "end" }],
        })
        await chat.locator("[data-composer-field]").fill(text)
        await chat.getByRole("button", { name: "Send" }).click()
        return folderOfTheNewChat(client, text, abort)
      }

      const works = await send("where are you?")
      assert.notEqual(works, folder)
      assert.equal(readFileSync(join(works, "a.txt"), "utf8"), "second\n")
      assert.equal(await placeOf(chat).count(), 0, "Simple mode names no place")

      writeFileSync(join(works, "made.txt"), "the chat's\n")
      assert.equal(await send("and now?"), works)
      const card = workCardIn(chat)
      await cardReads(card, "1 file changed", abort)
      assert.doesNotMatch(await chat.innerText(), /worktree/i)
      assert.equal(existsSync(join(folder, "made.txt")), false)
      await card.getByRole("button", { name: "Merge into main" }).click()
      await cardReads(card, "Merged into main", abort)
      assert.equal(readFileSync(join(folder, "made.txt"), "utf8"), "the chat's\n")
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
