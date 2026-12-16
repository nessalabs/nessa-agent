import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

const PROVIDER_ERROR =
  '{"type":"error","error":{"type":"invalid_request_error","message":"The provided model identifier is invalid."}}'

const QUEUED_FAILURES = 4

export default story(
  {
    rule: "TURN-015",
    scenario: "a-codex-failure-is-a-failed-turn-not-a-reply",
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
      "seed typed failure conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({
        steps: [
          {
            do: "session-failure",
            category: "limit",
            title: "You've hit your usage limit.",
            actions: [],
          },
        ],
      })
      const limitPrompt = "a codex turn past the usage limit"
      const seenBeforeLimit = await sendFromDock(
        client,
        conversationId,
        dock,
        limitPrompt,
      )
      const limited = await waitForTurn(
        client,
        conversationId,
        seenBeforeLimit,
        limitPrompt,
        abort,
        "the usage-limited turn to settle",
      )
      assert.equal(limited.turn.status, "failed")
      assert.equal(limited.turn.usageLimit?.provider, "codex")
      assert.equal(replyText(limited.turn), "")

      const failTurn = {
        steps: [
          {
            do: "session-failure",
            category: "request",
            title: PROVIDER_ERROR,
            actions: [],
          },
        ],
      }
      for (let queued = 0; queued < QUEUED_FAILURES; queued += 1)
        await codex.queueTurn(failTurn)
      const failPrompt = "a codex turn the provider refuses"
      const seenBeforeFail = await sendFromDock(client, conversationId, dock, failPrompt)
      const tries = await waitFor(
        async () =>
          (await client.conversation.read(conversationId)).messages.filter(
            (each) =>
              !seenBeforeFail.has(each.executionId) && each.userText === failPrompt,
          ),
        (tries) =>
          tries.length > 0 &&
          tries.every((each) => each.status === "failed" && !each.retryOwed),
        abort,
        "every try of the refused turn to fail with no retry owed",
      )
      for (const each of tries) assert.equal(replyText(each), "")

      const bubble = window.page
        .locator('[data-role="user"]', { hasText: failPrompt })
        .last()
      const row = bubble.locator("[data-message-failed]")
      await row.waitFor({ state: "visible", timeout: STEP_MS })
      const said = (await row.innerText()).trim()
      assert.match(said, /^Failed( after \d+ tries)?\s*·\s*Send again$/)
      await waitFor(
        async () => window.page.getByText("invalid_request_error").count(),
        (count) => count === 0,
        abort,
        "the provider's error text to stay out of the chat",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
