import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  chatThatSaysItsFolder,
  projectOf,
  repository,
} from "../../turns/chats-with-a-base.ts"
import { turnThatWrites } from "../../turns/turns-that-write.ts"
import { cardReads, workCardOf } from "../pages/work-card.ts"

export default story(
  {
    rule: "TURNCARD-003",
    scenario: "shown-in-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, remove } = repository(world.id)
    try {
      const { sessionId } = await chatThatSaysItsFolder(
        client,
        claude,
        {
          projectId: await projectOf(client, folder),
          base: { branch: "main", ownCopy: true },
        },
        abort,
      )
      const two = { "first.txt": "one\n", "a.txt": "the first turn's\n" }
      await turnThatWrites(client, claude, sessionId, two, abort, "change two files")
      const window = await people.owner.window("chromium")
      const page = window.page
      const card = await workCardOf(page, "Base eval", "where are you?")
      await cardReads(card, "2 files changed", abort)

      const one = { "second.txt": "two\n" }
      await turnThatWrites(client, claude, sessionId, one, abort, "and one more")
      await cardReads(card, "1 file changed", abort)
      const earlier = page.locator(".workspace-turn-count")
      assert.match(await earlier.innerText(), /^2 files/)

      await earlier.click()
      const diff = page.locator('[data-changes-view][data-changes-mode="diff"]')
      await diff.getByText("first.txt").first().waitFor()
      assert.equal(await diff.getByText("second.txt").count(), 0)

      await diff.locator("[data-turn-picker]").click()
      await page.getByRole("menuitemradio", { name: /and one more/ }).click()
      await diff.getByText("second.txt").first().waitFor()
      assert.equal(await diff.getByText("first.txt").count(), 0)

      await diff.locator("[data-turn-picker]").click()
      await page.getByRole("menuitemradio", { name: "All of this chat" }).click()
      await diff.getByText("first.txt").first().waitFor()
      await diff.getByText("second.txt").first().waitFor()
      assert.deepEqual(window.errors(), [])
    } finally {
      remove()
    }
  },
)
