import assert from "node:assert/strict"
import type { Page } from "playwright"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, chooseLayout, ownerWindow } from "../window/issues-view.ts"
import { seedIssue } from "../window/seed.ts"

const SELECTED =
  '.workspace-list [data-session-row][aria-selected="true"], .workspace-thread-row[aria-current="page"]'

async function inFront(page: Page, threadId: string, what: string): Promise<void> {
  await page
    .waitForFunction(
      ({ threadId, selected }) => {
        const rows = document.querySelectorAll(selected)
        const boxes = Array.from(
          document.querySelectorAll(
            ".workspace-conversation .workspace-dock [data-composer-field]",
          ),
        ).filter((box) => box.getBoundingClientRect().width > 0)
        return (
          rows.length === 1 &&
          rows[0]?.getAttribute("data-session-row") === threadId &&
          boxes.length === 1
        )
      },
      { threadId, selected: SELECTED },
      { timeout: 15_000 },
    )
    .catch(async () => {
      const shown = await page
        .locator(SELECTED)
        .evaluateAll((rows) => rows.map((row) => row.getAttribute("data-session-row")))
      throw new Error(
        `${what}: the chat in front is ${JSON.stringify(shown)}, not ${threadId}`,
      )
    })
}

export default story(
  {
    rule: "IBOARD-001",
    scenario: "three-columns-brings-the-chat-back",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const led = await asApp(people, (client) =>
      seedIssue(client, "Lead a chat", "working"),
    )
    const threadId = led.lead?.sessionId
    assert.ok(threadId, "the seeded task has no lead thread")
    const window = await ownerWindow(people)
    const page = window.page
    const chat = page.locator(`[data-session-row="${threadId}"]`).first()
    await chat.waitFor({ timeout: 30_000 })
    await chat.click()
    await inFront(page, threadId, "opened from the sidebar")
    await chooseLayout(page, "Issues")
    await page.locator(".issues-side").waitFor({ timeout: 15_000 })
    await chooseLayout(page, "Three columns")
    await inFront(page, threadId, "after Issues and back to three columns")
    assert.deepEqual(window.errors(), [])
  },
)
