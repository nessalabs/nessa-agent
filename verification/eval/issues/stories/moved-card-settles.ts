import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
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

export default story(
  {
    rule: "IBOARD-004",
    scenario: "moved-card-settles-in-its-column",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const projectId = await asApp(people, secondProject)
    const opened = await asApp(people, (client) =>
      client.issues
        .create({ projectId, title: "Moved to the backlog" })
        .then(({ issue }) => issue),
    )
    const window = await ownerWindow(people)
    const page = window.page
    await openProjectTasks(page)
    await showBoard(page)
    await settledIn(page, "Moved to the backlog", "todo")
    await card(page, "Moved to the backlog").focus()
    await page.keyboard.press("Space")
    await page.keyboard.press("ArrowLeft")
    await page.keyboard.press("Space")
    await settledIn(page, "Moved to the backlog", "backlog")
    const stored = await asApp(people, (client) =>
      client.issues.get({ issueId: opened.issueId }),
    )
    assert.equal(stored.issue.status, "backlog")
    assert.equal(stored.issue.revision, opened.revision + 1)
    assert.deepEqual(window.errors(), [])
  },
)
