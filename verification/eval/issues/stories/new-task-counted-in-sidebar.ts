import assert from "node:assert/strict"
import type { Page } from "playwright"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow } from "../window/issues-view.ts"
import { everyProject } from "../../src/client-steps.ts"

const sideCounts = (page: Page) =>
  page
    .locator(".issues-side [data-row]")
    .evaluateAll((rows) => rows.map((one) => one.getAttribute("aria-label") ?? ""))

async function readsAs(page: Page, want: readonly string[], what: string): Promise<void> {
  await page
    .waitForFunction(
      (want) => {
        const labels = Array.from(
          document.querySelectorAll(".issues-side [data-row]"),
        ).map((one) => one.getAttribute("aria-label") ?? "")
        return want.every((each) => labels.includes(each))
      },
      want,
      { timeout: 15_000 },
    )
    .catch(async () => {
      throw new Error(
        `${what}: the sidebar reads ${JSON.stringify(await sideCounts(page))}`,
      )
    })
}

export default story(
  {
    rule: "IBOARD-007",
    scenario: "new-task-is-counted-in-the-sidebar",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const other = await asApp(people, async (client) => {
      const made = await secondProject(client)
      await client.calls.issues.create({ projectId: "default", title: "Default's task" })
      return made
    })
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.channelId === other)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await readsAs(page, ["Tasks, 1"], "with one task")
    const projectRow = (labels: readonly string[]) =>
      labels.filter((label) => label.startsWith(name))
    assert.deepEqual(projectRow(await sideCounts(page)), [name])
    await asApp(people, (client) =>
      client.calls.issues
        .create({ projectId: other, title: "The second project's task" })
        .then(({ issue }) => issue),
    )
    await readsAs(page, ["Tasks, 2"], "after a task in the second project")
    assert.deepEqual(projectRow(await sideCounts(page)), [name])
    assert.deepEqual(window.errors(), [])
  },
)
