import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { openLibrary, waitForCards } from "../pages/library.ts"
import { card, menuItem } from "../pages/library-folders.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { makeChannel } from "../stores.ts"

export default story(
  {
    rule: "LIBACT-007",
    scenario: "same-menu-by-right-click",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifact.library",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const channelId = await makeChannel(owner, randomUUID())
    const { conversationId } = await owner.conversation.create({
      conversationId: randomUUID(),
      requestId: randomUUID(),
      agent: "codex",
      channelId,
    })
    await runTurn(
      owner,
      world.agent("codex"),
      conversationId,
      "publish a plan",
      [writeFile("outputs/plan.md", "# Plan\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await openLibrary(page)
    await waitForCards(page, ["plan.md"], abort, "the plan")
    assert.equal(
      await page.locator('[data-library-filter="where"], [data-library-add]').count(),
      0,
      "a gateway without folders or Nessa Cloud offers neither",
    )

    const items = () => page.getByRole("menuitem").allInnerTexts()
    await card(page, "plan.md").hover()
    await card(page, "plan.md").locator(".library-card-more").click()
    await menuItem(page, "Open").waitFor()
    const fromButton = await items()
    await page.keyboard.press("Escape")
    await menuItem(page, "Open").waitFor({ state: "detached" })
    await card(page, "plan.md").click({ button: "right" })
    await menuItem(page, "Open").waitFor()
    assert.deepEqual(await items(), fromButton, "right-click offers the same actions")

    await menuItem(page, "Delete").click()
    await page.locator('[data-delete-output-action="confirm"]').click()
    await waitForCards(page, [], abort, "the deleted plan leaves the Library")
  },
)
