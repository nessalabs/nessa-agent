import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  PROJECT_PAGE,
  PROJECT_TAB,
  openProject,
  openProjectTab,
  tabIds,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

const PILL = `${PROJECT_PAGE} .project-park-pill`

export default story(
  {
    rule: "PROJ-015",
    scenario: "park-key-moves-the-tab-to-the-pill",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort: run }) => {
    const abort = AbortSignal.any([run, AbortSignal.timeout(120_000)])
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.projectId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)
    await openProjectTab(page, "Tasks")
    await openProjectTab(page, "Browser")
    const browser = await waitForFront(
      page,
      (at) => at?.startsWith("web:") ?? false,
      abort,
    )

    await page.locator(`${PROJECT_TAB}[data-tab="${browser}"]`).focus({ timeout: 10_000 })
    await page.keyboard.press("Alt+ControlOrMeta+p")
    await waitFor(
      () => tabIds(page),
      (ids) => !ids.includes(browser),
      abort,
      "the parked tab to leave the strip",
    )
    assert.equal(
      await page.locator(PILL).getAttribute("aria-label", { timeout: 10_000 }),
      "1 parked",
    )

    await page.locator(PILL).click({ timeout: 10_000 })
    await page.locator(".project-park-row-open").first().click({ timeout: 10_000 })
    await waitFor(
      () => page.locator(PILL).getAttribute("data-selected"),
      (selected) => selected !== null,
      abort,
      "the parked tab to show in place",
    )
    assert.equal(
      await page.locator(`${PROJECT_TAB}[aria-selected="true"]`).count(),
      0,
      "no strip tab is in front while a parked tab shows",
    )
    const pill = await page.locator(PILL).evaluate((each) => {
      const name = each.querySelector(".project-park-front")
      const count = each.querySelector(".project-park-count")
      if (!name || !count) return null
      const text = document.createRange()
      text.selectNodeContents(name)
      const box = name.getBoundingClientRect()
      const drawn = text.getBoundingClientRect()
      return {
        cut: drawn.width > box.width + 1,
        before: drawn.left - box.left,
        after: count.getBoundingClientRect().left - drawn.right,
      }
    })
    assert.ok(pill, "the pill names the shown tab beside its count")
    assert.equal(pill.cut, false, "a short name is not cut off")
    assert.ok(
      pill.before <= 1 && pill.after <= 8,
      `the pill leaves empty space around a short name: ${JSON.stringify(pill)}`,
    )

    await page.locator(`${PROJECT_TAB}[data-tab="tasks"]`).click({ timeout: 10_000 })
    assert.equal(await waitForFront(page, "tasks", abort), "tasks")
    assert.equal(await page.locator(PILL).getAttribute("data-selected"), null)
    assert.equal(
      await page.locator(PILL).getAttribute("aria-label", { timeout: 10_000 }),
      "1 parked",
    )
    assert.deepEqual(window.errors(), [])
  },
)
