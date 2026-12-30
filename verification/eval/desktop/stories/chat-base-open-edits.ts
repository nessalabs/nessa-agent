import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { projectOf, repository } from "../../turns/chats-with-a-base.ts"
import { folderOfTheNewChat, newChatIn } from "../pages/base.ts"

export default story(
  {
    rule: "BASECHOICE-006",
    scenario: "open-edits-in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { folder, remove } = repository(world.id)
    try {
      await projectOf(client, folder)
      writeFileSync(join(folder, "a.txt"), "mine\n")
      const window = await people.owner.window("chromium")
      const chat = await newChatIn(window.page, "Base eval")
      await world.agent("claude").queueTurn({
        steps: [{ do: "text", chunks: ["cwd=${session.cwd}"] }, { do: "end" }],
      })
      await chat.locator("[data-composer-field]").fill("where are you?")
      await chat.getByRole("button", { name: "Send" }).click()
      assert.equal(await folderOfTheNewChat(client, "where are you?", abort), folder)
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
