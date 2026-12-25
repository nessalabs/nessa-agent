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

export default story(
  {
    rule: "AGENTSEL-007",
    scenario: "usage-limit-card-then-next",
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
      "seed usage-limit conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({ steps: [{ do: "usage-limit" }] })
      const limitPrompt = "trigger codex usage limit"
      const seen = await sendFromDock(client, conversationId, dock, limitPrompt)

      const { view, turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        limitPrompt,
        abort,
        "usage-limit turn to settle as failed",
      )
      assert.equal(turn.status, "failed")
      assert.equal(turn.usageLimit?.provider, "codex")
      assert.equal(turn.usageLimit?.recovery, "unknown")
      assert.equal(turn.error, undefined)
      assert.equal(
        view.messages.some((each) => each.retried && each.userText === limitPrompt),
        false,
      )

      await window.page
        .getByText("Usage limit reached")
        .first()
        .waitFor({ timeout: STEP_MS })
      await window.page
        .getByText("Reset time unknown")
        .first()
        .waitFor({ timeout: STEP_MS })

      const toggle = window.page.getByRole("checkbox", {
        name: "Auto-continue this project's threads when limits reset",
      })
      await toggle.check({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId }))
            .usageLimitAutoContinue,
        (enabled) => enabled === true,
        abort,
        "usageLimitAutoContinue to turn on",
      )
      await toggle.uncheck({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId }))
            .usageLimitAutoContinue,
        (enabled) => enabled === false,
        abort,
        "usageLimitAutoContinue to turn off",
      )

      const nextReply = "Answered after usage limit."
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [nextReply] }, { do: "end" }],
      })
      const nextPrompt = "follow-up message after usage limit"
      const seenAfter = await sendFromDock(client, conversationId, dock, nextPrompt)
      const { turn: nextTurn } = await waitForTurn(
        client,
        conversationId,
        seenAfter,
        nextPrompt,
        abort,
        "follow-up turn after usage limit to complete",
      )
      assert.equal(nextTurn.status, "completed")
      assert.ok(replyText(nextTurn).includes(nextReply))
      await window.page.getByText(nextReply).first().waitFor({ timeout: STEP_MS })
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
