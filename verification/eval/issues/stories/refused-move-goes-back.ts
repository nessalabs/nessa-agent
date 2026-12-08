import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import {
  WITH_WINDOW,
  card,
  openProjectTasks,
  ownerWindow,
  settledIn,
  showBoard,
} from "../window/issues-view.ts"

const TITLE = "Handed to an agent that is not here"

export default story(
  {
    rule: "IBOARD-004",
    scenario: "refused-move-goes-back",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const opened = await asApp(people, (client) =>
      client.issues.create({ projectId: "default", title: TITLE }),
    )
    const window = await ownerWindow(people)
    const page = window.page
    await openProjectTasks(page)
    await showBoard(page)
    await settledIn(page, TITLE, "todo")
    await card(page, TITLE).focus()
    await page.keyboard.press("Space")
    await page.keyboard.press("ArrowRight")
    await page.keyboard.press("Space")
    const picker = page.getByRole("dialog", { name: "Hand it to an agent" })
    await picker
      .getByRole("list", { name: "Start a new thread" })
      .getByRole("button", { name: /Claude/ })
      .click()
    const notice = page.locator(".issues-notice")
    await notice.first().waitFor({ timeout: 10_000 })
    await settledIn(page, TITLE, "todo")
    assert.equal(await notice.count(), 1, "the refusal is said more than once")
    assert.equal(await notice.getAttribute("data-notice"), "issue_thread_not_started")
    assert.equal(
      await notice.textContent(),
      "Its agent could not start a thread. Nothing changed.",
    )
    const stored = await asApp(people, (client) => client.issues.read(opened.issueId))
    assert.equal(stored.issue.status, "todo")
    assert.equal(stored.issue.version, opened.version)
    assert.equal(stored.issue.lead, undefined)
    assert.deepEqual(window.errors(), [])
  },
)
