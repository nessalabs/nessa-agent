import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IBOARD-008",
    scenario: "task-page-shows-no-empty-lines",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    await asApp(people, (client) =>
      client.calls.issues
        .create({ projectId: "default", title: "A new task with nothing on it" })
        .then(({ issue }) => issue),
    )
    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await row(page, "A new task with nothing on it").click()
    await page.locator(".issues-page .issue-comment-box").waitFor({ timeout: 10_000 })
    await page.waitForFunction(
      () =>
        !Array.from(document.querySelectorAll(".issues-page .issue-detail-quiet")).some(
          (line) => line.textContent?.startsWith("Reading"),
        ),
      undefined,
      { timeout: 15_000 },
    )
    const quiet = await page
      .locator(".issues-page .issue-detail-quiet")
      .evaluateAll((lines) => lines.map((line) => line.textContent ?? ""))
    assert.deepEqual(quiet, [], "the page shows empty-state lines")
    assert.equal(
      await page.locator(".issues-page kbd").count(),
      0,
      "the page shows key hints",
    )
    assert.deepEqual(window.errors(), [])
  },
)
