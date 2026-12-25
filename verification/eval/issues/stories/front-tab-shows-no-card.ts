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
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-006",
    scenario: "front-tab-shows-no-card",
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
    await openProjectTab(page, "Browser")
    const front = await waitForFront(page, (at) => at?.startsWith("web:") ?? false, abort)
    await page.locator(`${PROJECT_TAB}[data-tab="${front}"]`).hover()
    await page.waitForTimeout(900)
    assert.equal(
      await page.locator(".project-tab-card").count(),
      0,
      "resting on the front browser tab must open no card",
    )
    assert.deepEqual(window.errors(), [])
  },
)
