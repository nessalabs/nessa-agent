import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, sendFromDock, waitForTurn } from "../turns.ts"

const BEFORE_FAILURE = "partial text before failure"
const FAILURE_DIAGNOSTIC = "mock turn failed hard"
const NEXT_REPLY = "answered after failed turn"

export default story(
  {
    rule: "TURN-002",
    scenario: "failed-then-next-answered",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const created = await client.conversation.create({ agent: "codex" })
    const conversationId = created.conversationId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["seed reply"] }, { do: "end" }],
    })
    const seedText = "seed turn so chat is listed"
    await client.conversation.submit(
      client.conversation.prepare(conversationId, seedText),
    )
    const seed = await waitForTurn(
      client,
      conversationId,
      new Set(),
      seedText,
      abort,
      "the seed turn to complete",
    )
    assert.equal(seed.turn.status, "completed")

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    await world.agent("codex").queueTurn({
      steps: [
        { do: "text", chunks: [BEFORE_FAILURE] },
        { do: "fail", message: FAILURE_DIAGNOSTIC },
      ],
    })
    const failPrompt = "prompt that fails"
    const seenBeforeFail = await sendFromDock(client, conversationId, dock, failPrompt)
    const failed = await waitForTurn(
      client,
      conversationId,
      seenBeforeFail,
      failPrompt,
      abort,
      "the failing turn to settle failed",
    )
    assert.equal(failed.turn.status, "failed")
    await window.page.getByText(BEFORE_FAILURE).first().waitFor({ timeout: STEP_MS })

    await waitFor(
      async () => {
        const view = await client.conversation.read(conversationId)
        const tries = view.messages.filter(
          (each) => !seenBeforeFail.has(each.executionId) && each.userText === failPrompt,
        )
        const retries = await window.page
          .locator('[data-role="user"]', { hasText: failPrompt })
          .last()
          .locator("[data-retry]")
          .count()
        return (
          tries.length > 0 &&
          tries.every((each) => each.status === "failed" && !each.retryOwed) &&
          retries === 0
        )
      },
      (settled) => settled,
      abort,
      "the failed turn to finish with no retry owed",
    )

    const bubble = window.page
      .locator('[data-role="user"]', { hasText: failPrompt })
      .last()
    const row = bubble.locator("[data-message-failed]")
    await row.waitFor({ state: "visible", timeout: STEP_MS })
    const said = (await row.innerText()).trim()
    assert.match(said, /^Failed( after \d+ tries)?\s*·\s*Send again$/)
    assert.ok(
      !said.includes(FAILURE_DIAGNOSTIC),
      "the failure diagnostic must not be drawn under the user message",
    )
    assert.equal(
      await window.page
        .locator('[data-turn-terminal="failed"]', { hasText: FAILURE_DIAGNOSTIC })
        .count(),
      0,
    )
    const sameRow = await row.evaluate((node) => {
      const box = node.getBoundingClientRect()
      const button = node.querySelector("[data-turn-resend]")?.getBoundingClientRect()
      return button !== undefined && Math.abs(button.top - box.top) < box.height
    })
    assert.equal(sameRow, true, "Send again must sit on the failed row")

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: [NEXT_REPLY] }, { do: "end" }],
    })
    const nextPrompt = "follow-up message after failure"
    const seenBeforeNext = await sendFromDock(client, conversationId, dock, nextPrompt)
    const next = await waitForTurn(
      client,
      conversationId,
      seenBeforeNext,
      nextPrompt,
      abort,
      "the follow-up turn after failure to complete",
    )
    assert.equal(next.turn.status, "completed")
    await window.page.getByText(NEXT_REPLY).first().waitFor({ timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
