import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation, sendFromDock } from "../turns.ts"

const OVERLOADED = "Provider overloaded (529). Try again shortly."
const TRIES = 4
const FAILED_ROW = /^Failed after 4 tries\s*·\s*Send again$/

export default story(
  {
    rule: "TURN-006",
    scenario: "spent-retries-stay-failed",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed retry-spent conversation",
      abort,
    )

    const prompt = "passing failure on every retry attempt"
    const assertUiFailed = async (page: Page) => {
      const failedRow = page
        .locator('[data-role="user"]', { hasText: prompt })
        .locator("[data-message-failed]")
      await failedRow.waitFor({ state: "visible", timeout: STEP_MS })
      const said = (await failedRow.innerText()).trim()
      assert.match(said, FAILED_ROW)
      assert.equal(
        await page
          .locator('[data-turn-terminal="cancelled"]', { hasText: OVERLOADED })
          .count(),
        0,
      )
    }

    const window = await people.owner.window("chromium")
    let seen: ReadonlySet<string>
    try {
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({ steps: [{ do: "fail", message: OVERLOADED }] })
      seen = await sendFromDock(client, conversationId, dock, prompt)

      const triesOf = async () => {
        const view = await client.calls.sessions.get({ conversationId })
        return view.messages.filter(
          (each) => !seen.has(each.executionId) && each.userText === prompt,
        )
      }

      for (let attempt = 1; attempt < TRIES; attempt += 1) {
        await waitFor(
          triesOf,
          (tries) =>
            tries.length === attempt &&
            tries[attempt - 1]?.status === "failed" &&
            tries[attempt - 1]?.retryOwed === true,
          abort,
          `try ${attempt} of ${TRIES} to fail with retryOwed`,
        )
        await codex.queueTurn({ steps: [{ do: "fail", message: OVERLOADED }] })
      }

      const spent = await waitFor(
        triesOf,
        (tries) =>
          tries.length === TRIES &&
          tries.every((each) => each.status === "failed") &&
          !tries.some((each) => each.retryOwed),
        abort,
        "all four tries to fail with no retry owed",
      )
      assert.equal(spent.length, TRIES)

      await assertUiFailed(window.page)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }

    await world.server.restart()
    const restarted = await people.owner.app()
    const after = await waitFor(
      async () => {
        const view = await restarted.calls.sessions.get({ conversationId })
        return view.messages.filter(
          (each) => !seen.has(each.executionId) && each.userText === prompt,
        )
      },
      (tries) => tries.length === TRIES,
      abort,
      "spent chain to stay readable after gateway restart",
    )
    assert.deepEqual(
      after.map((each) => each.status),
      Array.from({ length: TRIES }, () => "failed"),
    )
    assert.equal(
      after.some((each) => each.retryOwed),
      false,
    )

    const afterWindow = await people.owner.window("chromium")
    try {
      await openChat(afterWindow.page, conversationId)
      await assertUiFailed(afterWindow.page)
      assert.deepEqual(afterWindow.errors(), [])
    } finally {
      await afterWindow.close()
    }
  },
)
