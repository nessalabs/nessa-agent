import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  PROJECT_PAGE,
  openProject,
  openProjectTab,
  tabIds,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-002",
    scenario: "new-tab-choice-takes-its-place",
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

    await openProjectTab(page, "New chat")
    const chatFront = await waitForFront(
      page,
      (at) => at?.startsWith("chat:") ?? false,
      abort,
    )
    assert.ok(chatFront.startsWith("chat:"))
    await page
      .locator(`${PROJECT_PAGE} .project-chat .desktop-composer [data-composer-field]`)
      .first()
      .waitFor({ timeout: 10_000 })

    await openProjectTab(page, "Browser")
    const browserFront = await waitForFront(
      page,
      (at) => at?.startsWith("web:") ?? false,
      abort,
    )
    assert.ok(browserFront.startsWith("web:"))

    const ids = await tabIds(page)
    assert.ok(!ids.some((id) => id?.startsWith("new:")), `left New tab open: ${ids}`)
    assert.deepEqual(window.errors(), [])
  },
)
