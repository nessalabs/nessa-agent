import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, chooseLayout, ownerWindow } from "../window/issues-view.ts"
import { ISSUES_PROJECT_ROW, PROJECT_CARD, PROJECTS_PLACE } from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-017",
    scenario: "unpin-and-pin-from-projects",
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
    await chooseLayout(page, "Issues")
    await page.locator(PROJECTS_PLACE).click({ timeout: 15_000 })
    const card = page.locator(PROJECT_CARD, {
      has: page.getByText(name, { exact: true }),
    })
    await card.waitFor({ timeout: 15_000 })
    const row = page.locator(ISSUES_PROJECT_ROW, {
      has: page.getByText(name, { exact: true }),
    })
    const inSidebar = () => row.count()
    const choose = async (item: string) => {
      await card.click({ button: "right" })
      await page.getByRole("menuitem", { name: item }).click({ timeout: 15_000 })
    }

    if ((await card.getAttribute("data-pinned")) !== null) {
      await choose("Unpin from sidebar")
      await waitFor(
        inSidebar,
        (count) => count === 0,
        abort,
        "the unpinned project to leave the sidebar",
      )
      assert.equal(await card.getAttribute("data-pinned"), null)
    }
    await choose("Pin to sidebar")
    await waitFor(
      inSidebar,
      (count) => count === 1,
      abort,
      "the pinned project to join the sidebar",
    )
    assert.equal(await card.getAttribute("data-pinned"), "true")

    await row.click({ button: "right" })
    await page
      .getByRole("menuitem", { name: "Unpin from sidebar" })
      .click({ timeout: 15_000 })
    await waitFor(
      inSidebar,
      (count) => count === 0,
      abort,
      "the project unpinned from its sidebar row to leave the sidebar",
    )
    assert.equal(await card.getAttribute("data-pinned"), null)
    await choose("Pin to sidebar")
    await waitFor(inSidebar, (count) => count === 1, abort, "the project pinned again")
    assert.deepEqual(window.errors(), [])
  },
)
