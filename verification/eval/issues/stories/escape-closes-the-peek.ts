import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IBOARD-005",
    scenario: "escape-closes-the-peek-to-the-list",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    await asApp(people, (client) =>
      client.calls.issues
        .create({ projectId: "default", title: "Peeked then closed" })
        .then(({ issue }) => issue),
    )
    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await row(page, "Peeked then closed").waitFor({ timeout: 15_000 })
    await page.locator(".issues-list").focus()
    await page.keyboard.press("j")
    await page.keyboard.press("Space")
    await page
      .locator(".issues-peek .issue-detail-title", { hasText: "Peeked then closed" })
      .waitFor({ timeout: 10_000 })
    await page.keyboard.press("Escape")
    await page.locator(".issues-peek").waitFor({ state: "detached", timeout: 10_000 })
    await page.waitForFunction(() =>
      document.activeElement?.classList.contains("issues-list"),
    )
    assert.deepEqual(window.errors(), [])
  },
)
