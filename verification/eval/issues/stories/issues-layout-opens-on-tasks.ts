import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, chooseLayout, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IBOARD-001",
    scenario: "issues-layout-opens-on-tasks",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    await asApp(people, (client) =>
      client.calls.issues
        .create({ projectId: "default", title: "Shown on Tasks" })
        .then(({ issue }) => issue),
    )
    const window = await ownerWindow(people)
    const page = window.page
    await chooseLayout(page, "Issues")
    await page.locator(".issues-view[data-scope='all']").waitFor({ timeout: 15_000 })
    const rows = await page
      .locator(".issues-side [data-row]")
      .evaluateAll((each) => each.map((one) => one.getAttribute("aria-label") ?? ""))
    assert.ok(rows[0]?.startsWith("Tasks"), `the sidebar starts with ${rows[0]}`)
    const tasks = page.locator(".issues-side [data-row]", { hasText: "Tasks" }).first()
    assert.equal(await tasks.getAttribute("aria-current"), "page")
    await row(page, "Shown on Tasks").waitFor({ timeout: 15_000 })
    assert.deepEqual(window.errors(), [])
  },
)
