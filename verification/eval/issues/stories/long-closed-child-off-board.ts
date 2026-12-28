import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import {
  WITH_WINDOW,
  openProjectTasks,
  ownerWindow,
  row,
  showBoard,
} from "../window/issues-view.ts"
import { subRowsRead } from "../window/sub-issues.ts"

const DAY = 24 * 60 * 60 * 1000
const PAST_THE_DONE_COLUMN = 15 * DAY

export default story(
  {
    rule: "IBOARD-006",
    scenario: "long-closed-child-is-listed-not-on-the-board",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const projectId = await asApp(people, secondProject)
    const closed = await asApp(people, async (client) => {
      const parent = (await client.issues.create({ projectId, title: "Old parent" }))
        .issue
      await client.issues.create({
        projectId,
        title: "Still open",
        parentIssueId: parent.issueId,
      })
      const child = (
        await client.issues.create({
          projectId,
          title: "Closed long ago",
          parentIssueId: parent.issueId,
        })
      ).issue
      return client.issues
        .setStatus({
          issueId: child.issueId,
          ifRevision: child.revision,
          action: "close",
        })
        .then(({ issue }) => issue)
    })
    const window = await ownerWindow(people)
    const page = window.page
    await page.clock.install({ time: closed.updatedAtMs + PAST_THE_DONE_COLUMN })
    await page.reload()
    await openProjectTasks(page)
    await page.getByRole("tab", { name: /^All/ }).click()
    await row(page, "Old parent").waitFor({ timeout: 15_000 })
    assert.equal(
      await row(page, "Closed long ago").count(),
      0,
      "the old child is in the list",
    )
    await row(page, "Old parent").click()
    await subRowsRead(
      page,
      {
        count: "1 of 2 done",
        meter: "50",
        rows: [
          { status: "todo", title: "Still open" },
          { status: "done", title: "Closed long ago" },
        ],
      },
      "an old child among the rows",
    )
    await page.getByRole("button", { name: "Back to the tasks" }).click()
    await showBoard(page)
    await page
      .locator(".issue-card", { hasText: "Still open" })
      .waitFor({ timeout: 10_000 })
    assert.equal(
      await page.locator(".issue-card", { hasText: "Closed long ago" }).count(),
      0,
      "the old child is on the board",
    )
    assert.deepEqual(window.errors(), [])
  },
)
