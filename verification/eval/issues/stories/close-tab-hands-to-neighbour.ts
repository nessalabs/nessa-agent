import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  PROJECT_TAB,
  frontTab,
  openProject,
  openProjectTab,
  tabIds,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-004",
    scenario: "close-hands-the-front-to-the-neighbour",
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
    await page.keyboard.press("ControlOrMeta+t")
    const fresh = await waitForFront(page, (at) => at?.startsWith("new:") ?? false, abort)
    const panesBefore = await page.locator("[data-pane-key]").count()

    const before = await tabIds(page)
    const neighbour =
      before[before.indexOf(fresh) + 1] ?? before[before.indexOf(fresh) - 1]
    assert.ok(neighbour, "expected a neighbour tab")

    await page.locator(`${PROJECT_TAB}[data-tab="${fresh}"]`).focus()
    await page.keyboard.press("Delete")
    await page.waitForFunction(
      (closed) =>
        !Array.from(document.querySelectorAll('.project-tabs [role="tab"]')).some(
          (each) => each.getAttribute("data-tab") === closed,
        ),
      fresh,
      { timeout: 5_000 },
    )
    assert.equal(await frontTab(page), neighbour)
    await page.waitForFunction(
      () =>
        document.activeElement?.getAttribute("role") === "tab" &&
        document.activeElement.getAttribute("aria-selected") === "true",
      undefined,
      { timeout: 5_000 },
    )
    assert.equal(
      await page.locator("[data-pane-key]").count(),
      panesBefore,
      "closing a tab must not close a pane under the page",
    )

    await page.locator(`${PROJECT_TAB}[data-tab="lead"]`).click()
    assert.equal(await waitForFront(page, "lead", abort), "lead")
    const kept = await tabIds(page)
    const surface = await page
      .locator("[data-surface]")
      .first()
      .getAttribute("data-surface")
    if (surface === "browser") await page.keyboard.press("Alt+Meta+w")
    await page.waitForTimeout(200)
    assert.deepEqual(await tabIds(page), kept, "closing on lead must change no tabs")
    assert.equal(await frontTab(page), "lead")
    assert.deepEqual(window.errors(), [])
  },
)
