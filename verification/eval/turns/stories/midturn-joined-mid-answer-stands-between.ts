import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const FIRST = "mine is PC PNP"
const BEFORE = "Looking it up."
const JOINED = "and express entry"
const AFTER = `Steered: ${JOINED}`

async function drawnOrder(page: Page): Promise<string[]> {
  const rows = await page.locator(".workspace-message").allInnerTexts()
  return [FIRST, BEFORE, JOINED, AFTER]
    .map((words) => ({
      words,
      at: rows.findIndex((row) =>
        words === JOINED
          ? row.includes(JOINED) && !row.includes(AFTER)
          : row.includes(words),
      ),
    }))
    .filter(({ at }) => at >= 0)
    .sort((a, b) => a.at - b.at)
    .map(({ words }) => words)
}

export default story(
  {
    rule: "MIDTURN-009",
    scenario: "joined-mid-answer-stands-between",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed joined-order conversation",
      abort,
    )
    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)
    await claude.queueTurn({
      steps: [{ do: "text", chunks: [BEFORE] }, { do: "wait-cancel" }],
    })
    const seen = await sendFromDock(client, conversationId, dock, FIRST)
    await window.page.getByText(BEFORE).first().waitFor({ timeout: STEP_MS })
    const box = dock.locator("[data-composer-field]")
    await box.fill(JOINED)
    await box.press("Enter")
    await window.page.getByText(AFTER).first().waitFor({ timeout: STEP_MS })

    const wanted = [FIRST, BEFORE, JOINED, AFTER]
    assert.deepEqual(await drawnOrder(window.page), wanted)

    await dock
      .getByRole("button", { name: "Stop", exact: true })
      .click({ timeout: STEP_MS })
    await waitForTurn(client, conversationId, seen, FIRST, abort, "the turn to stop")
    await window.page.reload()
    await openChat(window.page, conversationId)
    await window.page.getByText(AFTER).first().waitFor({ timeout: STEP_MS })
    assert.deepEqual(await drawnOrder(window.page), wanted)
    assert.deepEqual(window.errors(), [])
  },
)
