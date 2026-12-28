import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { PROJECT_TAB, openProject, tabIds, waitForFront } from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-004",
    scenario: "held-close-key-closes-one-tab",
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

    await page.keyboard.press("ControlOrMeta+t")
    const fresh = await waitForFront(page, (at) => at?.startsWith("new:") ?? false, abort)
    const panesBefore = await page.locator("[data-pane-key]").count()
    const before = await tabIds(page)
    const surface = await page
      .locator("[data-surface]")
      .first()
      .getAttribute("data-surface")

    await page.locator(`${PROJECT_TAB}[data-tab="${fresh}"]`).click()
    await page.evaluate(
      ({ alt }) =>
        (document.activeElement ?? document.body).dispatchEvent(
          new KeyboardEvent("keydown", {
            code: "KeyW",
            key: "w",
            metaKey: true,
            altKey: alt,
            repeat: true,
            bubbles: true,
            cancelable: true,
          }),
        ),
      { alt: surface === "browser" },
    )
    await page.waitForTimeout(200)
    assert.deepEqual(await tabIds(page), before, "a repeated close key must close no tab")
    assert.equal(await page.locator("[data-pane-key]").count(), panesBefore)
    assert.deepEqual(window.errors(), [])
  },
)
