import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, chooseLayout, ownerWindow } from "../window/issues-view.ts"
import { ISSUES_PROJECT_ROW, PROJECT_CARD, PROJECTS_PLACE } from "../window/projects.ts"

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
      const listed = await client.channels.list()
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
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
    const pin = card.locator(".projects-card-pin")

    if ((await card.getAttribute("data-pinned")) !== null) {
      await card.hover()
      await pin.click()
      await waitFor(
        inSidebar,
        (count) => count === 0,
        abort,
        "the unpinned project to leave the sidebar",
      )
      assert.equal(await card.getAttribute("data-pinned"), null)
    }
    await card.hover()
    await pin.click()
    await waitFor(
      inSidebar,
      (count) => count === 1,
      abort,
      "the pinned project to join the sidebar",
    )
    assert.equal(await card.getAttribute("data-pinned"), "true")
    assert.equal(await pin.getAttribute("aria-pressed"), "true")
    assert.deepEqual(window.errors(), [])
  },
)
