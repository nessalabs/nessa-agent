import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  PROJECT_TAB,
  openProject,
  openProjectTab,
  tabIds,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-002",
    scenario: "open-kind-is-brought-forward",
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
    await page.locator(`${PROJECT_TAB}[data-tab="lead"]`).click()
    assert.equal(await waitForFront(page, "lead", abort), "lead")

    await page.keyboard.press("ControlOrMeta+t")
    await waitForFront(page, (at) => at?.startsWith("new:") ?? false, abort)
    await page.locator(".project-new-tab-tile", { hasText: "Tasks" }).click()
    assert.equal(await waitForFront(page, "tasks", abort), "tasks")

    const ids = await tabIds(page)
    assert.equal(
      ids.filter((id) => id === "tasks").length,
      1,
      `Tasks opened twice: ${JSON.stringify(ids)}`,
    )
    assert.ok(
      !ids.some((id) => id?.startsWith("new:")),
      `choosing already-open Tasks left a New tab: ${JSON.stringify(ids)}`,
    )
    assert.deepEqual(window.errors(), [])
  },
)
