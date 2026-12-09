import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { frontTab, openProject, waitForFront } from "../window/projects.ts"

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
      const listed = await client.channels.list()
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)
    assert.equal(await waitForFront(page, "lead", abort), "lead")

    await page.keyboard.press("ControlOrMeta+n")
    const dialog = page.getByRole("dialog", { name: "New task" })
    await dialog.waitFor({ timeout: 10_000 })
    assert.equal(await frontTab(page), "tasks", "Cmd+N on a project must front Tasks")
    await page.keyboard.press("Escape")
    await dialog.waitFor({ state: "detached", timeout: 5_000 })
    assert.deepEqual(window.errors(), [])
  },
)
