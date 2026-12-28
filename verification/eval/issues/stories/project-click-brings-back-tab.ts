import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  ISSUES_PROJECT_ROW,
  PROJECT_TAB,
  clickProject,
  frontTab,
  openProject,
  openProjectTab,
  tabIds,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-001",
    scenario: "click-brings-back-the-last-front-tab",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    await asApp(people, (client) => secondProject(client, "Other work"))
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.projectId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)
    assert.deepEqual(
      await tabIds(page),
      [],
      "a project with only its coordinator shows no tabs",
    )
    await openProjectTab(page, "Tasks")
    assert.equal(await waitForFront(page, "tasks", abort), "tasks")
    assert.equal(
      await page.locator(`${PROJECT_TAB}[data-tab="lead"]`).getAttribute("title"),
      name,
    )
    assert.equal(
      await page.locator(`${PROJECT_TAB}[data-tab="lead"] .project-tab-close`).count(),
      0,
      "lead tab must have no close button",
    )

    const other = page.locator(ISSUES_PROJECT_ROW).filter({ hasNotText: name }).first()
    await other.click()
    await page.waitForFunction(
      ({ excluded, rowSelector }) => {
        const current = document.querySelector(`${rowSelector}[aria-current="page"]`)
        return current !== null && !(current.textContent ?? "").includes(excluded)
      },
      { excluded: name, rowSelector: ISSUES_PROJECT_ROW },
      { timeout: 10_000 },
    )
    await clickProject(page, name)
    assert.equal(await waitForFront(page, "tasks", abort), "tasks")
    assert.equal(await frontTab(page), "tasks")
    assert.deepEqual(window.errors(), [])
  },
)
