import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { answerReviewCard, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

const LARGE_BYTES = 24 * 1024

export default story(
  {
    rule: "REVIEW-002",
    scenario: "review-over-16-kb",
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
      "seed large-review conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    const allowedReply = "Large review allowed."
    await codex.queueTurn({
      steps: [
        {
          do: "permission",
          title: "A large review",
          kind: "execute",
          rawInput: { payload: "x".repeat(LARGE_BYTES) },
          allow: [{ do: "text", chunks: [allowedReply] }],
          deny: [{ do: "text", chunks: ["Large review denied."] }],
        },
        { do: "end" },
      ],
    })

    const prompt = "run review larger than 16 KB"
    const seen = await sendFromDock(client, conversationId, dock, prompt)
    await answerReviewCard(
      client,
      window.page,
      conversationId,
      "allow",
      abort,
      "A large review",
    )

    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "large review turn to complete",
    )
    assert.equal(turn.status, "completed")
    assert.ok(replyText(turn).includes(allowedReply))
    await window.page.getByText(allowedReply).first().waitFor({ timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
