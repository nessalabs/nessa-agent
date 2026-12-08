import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import {
  WITH_WINDOW,
  card,
  cardColumn,
  openProjectTasks,
  ownerWindow,
  settledIn,
  showBoard,
} from "../window/issues-view.ts"

const TITLE = "Held while the gateway is away"
const BOARD = ".project-page .issues-view[data-project]"

export default story(
  {
    rule: "IBOARD-004",
    scenario: "board-not-live-refuses-moves",
    needs: [...WITH_WINDOW, "fault.kill"],
    world: agentWorld(),
  },
  async ({ people, world }) => {
    const opened = await asApp(people, (client) =>
      client.issues.create({ projectId: "default", title: TITLE }),
    )
    const window = await ownerWindow(people)
    const page = window.page
    await openProjectTasks(page)
    await showBoard(page)
    await settledIn(page, TITLE, "todo")
    assert.equal(await card(page, TITLE).getAttribute("data-disabled"), null)
    await world.faults.kill("gateway", "SIGTERM")
    await page.locator(`${BOARD}:not([data-phase='live'])`).waitFor({ timeout: 30_000 })
    assert.equal(await card(page, TITLE).getAttribute("data-disabled"), "true")
    await card(page, TITLE).focus()
    await page.keyboard.press("Space")
    await page.keyboard.press("ArrowLeft")
    await page.keyboard.press("Space")
    assert.equal(await cardColumn(page, TITLE), "todo")
    await world.server.restart()
    await page.locator(`${BOARD}[data-phase='live']`).waitFor({ timeout: 60_000 })
    await settledIn(page, TITLE, "todo")
    assert.equal(await card(page, TITLE).getAttribute("data-disabled"), null)
    const stored = await asApp(people, (client) => client.issues.read(opened.issueId))
    assert.equal(stored.issue.status, "todo")
    assert.equal(stored.issue.version, opened.version)
  },
)
