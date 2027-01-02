import assert from "node:assert/strict"
import {
  advancedMode,
  gateway,
  mock,
  openSettingsTab,
  story,
  waitFor,
} from "../../src/index.ts"
import { closeSettings, settingsPanel } from "../../src/window-settings.ts"
import { projectOf, repository } from "../../turns/chats-with-a-base.ts"
import {
  chooseProjectFolder,
  folderOfTheNewChat,
  newChatIn,
  placeReads,
} from "../pages/base.ts"

export default story(
  {
    rule: "BASECHOICE-007",
    scenario: "usual-place-in-the-window",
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
      const page = window.page
      const send = async (chat: Awaited<ReturnType<typeof newChatIn>>, text: string) => {
        await claude.queueTurn({
          steps: [{ do: "text", chunks: ["cwd=${session.cwd}"] }, { do: "end" }],
        })
        await chat.locator("[data-composer-field]").fill(text)
        await chat.getByRole("button", { name: "Send" }).click()
        return folderOfTheNewChat(client, text, abort)
      }

      await advancedMode(page, abort)
      await closeSettings(page, abort)
      await placeReads(
        await newChatIn(page, "Base eval"),
        "Project folder, on main",
        abort,
      )

      await openSettingsTab(page, abort, "Chat", "Worktrees")
      const choice = page.locator(
        `${settingsPanel} [data-setting="new-chats-work-in"] [data-choice-trigger]`,
      )
      assert.equal(await choice.getAttribute("data-choice"), "folder")
      await choice.click()
      await page.getByRole("menuitemradio", { name: "Own worktree", exact: true }).click()
      await waitFor(
        () => choice.getAttribute("data-choice"),
        (now) => now === "own",
        abort,
        "the setting to read Own worktree",
      )
      await closeSettings(page, abort)

      const first = await newChatIn(page, "Base eval")
      await placeReads(first, "Own worktree, from main", abort)
      const works = await send(first, "where is the first?")
      assert.notEqual(works, folder)

      const second = await newChatIn(page, "Base eval")
      await placeReads(second, "Own worktree, from main", abort)
      await chooseProjectFolder(page, second)
      await placeReads(second, "Project folder, on main", abort)
      assert.equal(await send(second, "where is the second?"), folder)

      await page.reload()
      const third = await newChatIn(page, "Base eval")
      await placeReads(third, "Own worktree, from main", abort)
      const apart = await send(third, "where is the third?")
      assert.ok(apart !== folder && apart !== works, "each chat has its own worktree")
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
