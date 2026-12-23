import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IBOARD-005",
    scenario: "peek-shows-a-new-comment",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const opened = await asApp(people, (client) =>
      client.calls.issues
        .create({
          projectId: "default",
          title: "Peeked at",
          description: "What the peek reads first.",
        })
        .then(({ issue }) => issue),
    )
    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await row(page, "Peeked at").waitFor({ timeout: 15_000 })
    await page.locator(".issues-list").focus()
    await page.keyboard.press("j")
    await page.keyboard.press("Space")
    const peek = page.locator(".issues-peek")
    await peek.getByText("What the peek reads first.").waitFor({ timeout: 10_000 })
    await asApp(people, (client) =>
      client.calls.issues.addComment({
        issue: opened.issueId,
        body: "Said while it was open.",
      }),
    )
    await peek.getByText("Said while it was open.").waitFor({ timeout: 15_000 })
    assert.deepEqual(window.errors(), [])
  },
)
