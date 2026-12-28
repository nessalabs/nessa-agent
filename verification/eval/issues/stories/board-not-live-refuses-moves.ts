import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import {
  WITH_WINDOW,
  card,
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
  async ({ people, world, abort }) => {
    const projectId = await asApp(people, secondProject)
    const opened = await asApp(people, (client) =>
      client.issues.create({ projectId, title: TITLE }).then(({ issue }) => issue),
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
    assert.ok(
      await card(page, TITLE).evaluate((each) => each === document.activeElement),
      "the disabled card took no focus, so the keys reached nothing",
    )
    await page.keyboard.press("Space")
    await page.keyboard.press("ArrowLeft")
    await page.keyboard.press("Space")
    const stayed = await page.evaluate(
      (title) =>
        new Promise<string>((resolve) => {
          let frames = 0
          const look = () => {
            const found = Array.from(document.querySelectorAll(".issue-card")).find(
              (each) => each.textContent?.includes(title),
            )
            const where = found?.closest("[data-status]")?.getAttribute("data-status")
            if (where !== "todo" || found?.querySelector("[data-pending]"))
              return resolve(`moved to ${where} or pending`)
            if (++frames >= 30) return resolve("todo")
            requestAnimationFrame(look)
          }
          look()
        }),
      TITLE,
    )
    assert.equal(stayed, "todo", "a card moved while the board was not live")
    await world.server.restart()
    await page.locator(`${BOARD}[data-phase='live']`).waitFor({ timeout: 60_000 })
    await settledIn(page, TITLE, "todo")
    await waitFor(
      () => card(page, TITLE).getAttribute("data-disabled"),
      (disabled) => disabled === null,
      abort,
      "the card to move again once the board is live",
    )
    const stored = await asApp(people, (client) =>
      client.issues.get({ issueId: opened.issueId }),
    )
    assert.equal(stored.issue.status, "todo")
    assert.equal(stored.issue.revision, opened.revision)
  },
)
