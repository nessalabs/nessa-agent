import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  ISSUES_PROJECT_ROW,
  openProject,
  openProjectTab,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-001",
    scenario: "double-click-puts-the-caret-in-the-lead",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.projectId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)
    await openProjectTab(page, "Tasks")
    assert.equal(await waitForFront(page, "tasks", abort), "tasks")

    const row = page
      .locator(ISSUES_PROJECT_ROW, { has: page.getByText(name, { exact: true }) })
      .first()
    await row.dblclick()
    assert.equal(await waitForFront(page, "lead", abort), "lead")
    await page.waitForFunction(
      () =>
        Boolean(
          document.activeElement?.matches(
            ".project-chat .desktop-composer [data-composer-field]",
          ),
        ),
      undefined,
      { timeout: 5_000 },
    )
    assert.deepEqual(window.errors(), [])
  },
)
