import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { projectOf, repository } from "../../turns/chats-with-a-base.ts"
import {
  chooseBranch,
  chooseOwnWorktree,
  folderOfTheNewChat,
  newChatIn,
  placeOf,
  placeReads,
} from "../pages/base.ts"

export default story(
  {
    rule: "BASECHOICE-005",
    scenario: "refused-branch-in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, deleteBranch, remove } = repository(world.id)
    try {
      await projectOf(client, folder)
      const window = await people.owner.window("chromium")
      const page = window.page
      await advancedMode(page, abort)
      await closeSettings(page, abort)

      const chat = await newChatIn(page, "Base eval")
      await placeReads(chat, "Project folder, on main", abort)
      await chooseOwnWorktree(page, chat)
      await chooseBranch(page, chat, "older")
      deleteBranch("older")
      await chat.locator("[data-composer-field]").fill("where are you?")
      await chat.getByRole("button", { name: "Send" }).click()

      await chat.getByText("Branch not found").waitFor()
      await waitFor(
        () => placeOf(chat).isEnabled(),
        (open) => open,
        abort,
        "the place to open again",
      )
      await chooseBranch(page, chat, "main")
      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["cwd=${session.cwd}"] }, { do: "end" }],
      })
      await chat.getByRole("button", { name: /^(Try again|Resend|Send again)/ }).click()
      const works = await folderOfTheNewChat(client, "where are you?", abort)
      assert.notEqual(works, folder)
      assert.equal(readFileSync(join(works, "a.txt"), "utf8"), "second\n")
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
