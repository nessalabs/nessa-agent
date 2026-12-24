import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import {
  chooseFilter,
  openLibrary,
  searchLibrary,
  waitForCards,
} from "../pages/library.ts"
import { makeChannel } from "../stores.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "LIBRARY-020",
    scenario: "library-lists-and-filters",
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
    const agent = world.agent("codex")
    const channelId = await makeChannel(owner, randomUUID())
    const { conversationId: chat } = await newChat(owner, {
      conversationId: randomUUID(),
      requestId: randomUUID(),
      agent: "codex",
      channelId,
    })
    await runTurn(
      owner,
      agent,
      chat,
      "publish a plan, then a page",
      [
        writeFile("outputs/plan.md", "# Plan\n"),
        publish("outputs/plan.md"),
        writeFile("outputs/page.html", "<p>page</p>\n"),
        publish("outputs/page.html"),
      ],
      "published both",
      abort,
    )

    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await openLibrary(page)
    await waitForCards(
      page,
      ["page.html", "plan.md"],
      abort,
      "both artifacts, newest first",
    )

    await chooseFilter(page, "type", "Pages")
    await waitForCards(page, ["page.html"], abort, "only the page under Pages")
    await chooseFilter(page, "type", "Any type")

    await searchLibrary(page, "plan")
    await waitForCards(page, ["plan.md"], abort, "only the plan for the word plan")
    await searchLibrary(page, "")

    await chooseFilter(page, "from", "Shared with me")
    await waitForCards(page, [], abort, "nothing shared with the owner")
    assert.equal(
      await page.locator("[data-library-page] .library-empty").innerText(),
      "Nothing matches.",
    )
    const fromChoices = await page
      .locator("[data-library-filter='from']")
      .click()
      .then(() => page.getByRole("menuitemradio").allInnerTexts())
    assert.deepEqual(
      fromChoices.map((text) => text.trim()),
      ["Anyone", "Made for me", "Shared with me"],
      "From names people, never agents",
    )
    await page.getByRole("menuitemradio", { name: "Anyone", exact: true }).click()

    await waitForCards(page, ["page.html", "plan.md"], abort, "both artifacts again")
    await page.locator('[data-library-card="plan.md"] .library-card-open').click()
    await page.locator("[data-artifact-view]").first().waitFor()
    assert.equal(
      await page.locator("[data-library-page]").count(),
      0,
      "opening an artifact leaves the Library for its chat",
    )
  },
)
