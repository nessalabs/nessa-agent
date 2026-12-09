import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  ISSUES_PROJECT_ROW,
  PROJECT_TAB,
  frontTab,
  openProject,
  openProjectTab,
  waitForFront,
} from "../window/projects.ts"

export default story(
  {
    rule: "PROJ-001",
    scenario: "click-brings-back-the-last-front-tab",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await client.channels.list()
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)
    assert.equal(await waitForFront(page, "lead", abort), "lead")
    assert.equal(
      await page.locator(`${PROJECT_TAB}[data-tab="lead"]`).getAttribute("title"),
      `${name} lead`,
    )
    assert.equal(
      await page.locator(`${PROJECT_TAB}[data-tab="lead"] .project-tab-close`).count(),
      0,
      "lead tab must have no close button",
    )
    await openProjectTab(page, "Tasks")
    assert.equal(await waitForFront(page, "tasks", abort), "tasks")

    const other = page.locator(ISSUES_PROJECT_ROW).filter({ hasNotText: name }).first()
    await other.click()
    await page.waitForFunction(
      (excluded) => {
        const current = document.querySelector(
          '.issues-side [aria-labelledby="issues-side-projects"] [data-row][aria-current="page"]',
        )
        return current !== null && !(current.textContent ?? "").includes(excluded)
      },
      name,
      { timeout: 10_000 },
    )
    await page
      .locator(ISSUES_PROJECT_ROW, { has: page.getByText(name, { exact: true }) })
      .first()
      .click()
    assert.equal(await waitForFront(page, "tasks", abort), "tasks")
    assert.equal(await frontTab(page), "tasks")
    assert.deepEqual(window.errors(), [])
  },
)
