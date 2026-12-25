import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { PROJECT_PAGE, openProject, tabIds, waitForFront } from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-003",
    scenario: "cmd-n-opens-new-task",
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
    await page
      .locator(`${PROJECT_PAGE} .project-chat`)
      .first()
      .waitFor({ timeout: 10_000 })
    assert.deepEqual(await tabIds(page), [], "a project with only its lead shows no tabs")

    await page.keyboard.press("ControlOrMeta+n")
    const dialog = page.getByRole("dialog", { name: "New task" })
    await dialog.waitFor({ timeout: 10_000 })
    assert.equal(await waitForFront(page, "tasks", abort), "tasks")
    await page.keyboard.press("Escape")
    await dialog.waitFor({ state: "detached", timeout: 5_000 })
    assert.deepEqual(window.errors(), [])
  },
)
