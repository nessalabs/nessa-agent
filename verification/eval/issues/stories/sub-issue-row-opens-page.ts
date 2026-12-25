import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openProjectTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IBOARD-006",
    scenario: "sub-issue-row-opens-its-page",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const projectId = await asApp(people, secondProject)
    await asApp(people, async (client) => {
      const parent = (await client.issues.create({ projectId, title: "Holds a child" }))
        .issue
      await client.issues.create({
        projectId,
        title: "The child itself",
        parentIssueId: parent.issueId,
      })
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProjectTasks(page)
    await row(page, "Holds a child").click()
    await page
      .locator(".issues-page .issue-sub", { hasText: "The child itself" })
      .click({ timeout: 10_000 })
    await page
      .locator(".issues-page .issue-detail-title", { hasText: "The child itself" })
      .waitFor({ timeout: 10_000 })
    assert.deepEqual(window.errors(), [])
  },
)
