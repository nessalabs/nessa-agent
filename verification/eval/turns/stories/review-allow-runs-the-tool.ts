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

export default story(
  {
    rule: "REVIEW-001",
    scenario: "allow-runs-the-tool",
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
      "seed review allow conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    const allowedReply = "Tool ran after allow."
    await codex.queueTurn({
      steps: [
        {
          do: "permission",
          title: "Report the rows",
          kind: "execute",
          rawInput: { command: "echo rows" },
          allow: [{ do: "text", chunks: [allowedReply] }],
          deny: [{ do: "text", chunks: ["Tool was denied."] }],
        },
        { do: "end" },
      ],
    })

    const prompt = "run guarded tool with allow"
    const seen = await sendFromDock(client, conversationId, dock, prompt)
    await answerReviewCard(
      client,
      window.page,
      conversationId,
      "allow",
      abort,
      "Report the rows",
    )

    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "allowed permission turn to complete",
    )
    assert.equal(turn.status, "completed")
    assert.ok(replyText(turn).includes(allowedReply))
    await window.page.getByText(allowedReply).first().waitFor({ timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
