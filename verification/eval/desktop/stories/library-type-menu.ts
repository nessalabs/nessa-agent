import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import {
  chooseFilter,
  openLibrary,
  searchLibrary,
  waitForCards,
  waitForTypeChoices,
} from "../pages/library.ts"
import { makeChannel } from "../stores.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "LIBRARY-026",
    scenario: "library-type-menu-offers-what-exists",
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
      "publish a plan, a page and some data",
      [
        writeFile("outputs/plan.md", "# Plan\n"),
        publish("outputs/plan.md"),
        writeFile("outputs/page.html", "<p>page</p>\n"),
        publish("outputs/page.html"),
        writeFile("outputs/rows.csv", "a,b\n1,2\n"),
        publish("outputs/rows.csv"),
      ],
      "published all three",
      abort,
    )

    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await openLibrary(page)
    await waitForCards(page, ["rows.csv", "page.html", "plan.md"], abort, "all three")
    await waitForTypeChoices(
      page,
      ["Any type", "Documents", "Pages", "Spreadsheets"],
      abort,
      "only the kinds there is something of, in the catalog's order",
    )
    await page.locator('[data-library-filter="type"]').click()
    const iconed = await page
      .getByRole("menuitemradio")
      .evaluateAll((items) =>
        items.map((item) => item.querySelector(":scope > svg") !== null),
      )
    assert.deepEqual(iconed, [true, true, true, true], "every choice carries its icon")
    await page.keyboard.press("Escape")

    await chooseFilter(page, "type", "Pages")
    await waitForCards(page, ["page.html"], abort, "only the page under Pages")
    await waitForTypeChoices(
      page,
      ["Any type", "Documents", "Pages", "Spreadsheets"],
      abort,
      "picking a type hides no other kind from the menu",
    )
    await chooseFilter(page, "type", "Any type")

    await searchLibrary(page, "plan")
    await waitForCards(page, ["plan.md"], abort, "only the plan for the word plan")
    await waitForTypeChoices(
      page,
      ["Any type", "Documents"],
      abort,
      "the search narrows the kinds offered",
    )
  },
)
