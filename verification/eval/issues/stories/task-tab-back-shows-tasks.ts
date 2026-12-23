import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow, row } from "../window/issues-view.ts"
import {
  PROJECT_TAB,
  openProject,
  openProjectTab,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-003",
    scenario: "back-shows-the-tasks-list",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const title = "Task tab returns to Tasks"
    await asApp(people, (client) =>
      client.calls.issues.create({ projectId, title }).then(({ issue }) => issue),
    )
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)
    await openProjectTab(page, "Tasks")
    await row(page, title).waitFor({ timeout: 15_000 })
    await row(page, title).click({ modifiers: ["ControlOrMeta"] })

    const taskTab = page.locator(`${PROJECT_TAB}[title="${title}"]`)
    await taskTab.waitFor({ timeout: 10_000 })
    const tabId = await taskTab.getAttribute("data-tab")
    assert.ok(tabId)
    await taskTab.click()
    assert.equal(await waitForFront(page, tabId, abort), tabId)
    await page
      .locator(".issues-page .issue-detail-title", { hasText: title })
      .waitFor({ timeout: 10_000 })
    await page.getByRole("button", { name: "Back to the tasks" }).click()
    assert.equal(await waitForFront(page, "tasks", abort), "tasks")
    assert.deepEqual(window.errors(), [])
  },
)
