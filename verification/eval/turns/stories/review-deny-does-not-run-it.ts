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
    scenario: "deny-does-not-run-it",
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
      "seed review deny conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    const deniedReply = "Tool blocked by deny."
    await codex.queueTurn({
      steps: [
        {
          do: "permission",
          title: "Report the rows",
          kind: "execute",
          rawInput: { command: "echo rows" },
          allow: [{ do: "text", chunks: ["Tool should not run."] }],
          deny: [{ do: "text", chunks: [deniedReply] }],
        },
        { do: "end" },
      ],
    })

    const prompt = "run guarded tool with deny"
    const seen = await sendFromDock(client, conversationId, dock, prompt)
    await answerReviewCard(
      client,
      window.page,
      conversationId,
      "deny",
      abort,
      "Report the rows",
    )

    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "denied permission turn to complete",
    )
    assert.equal(turn.status, "completed")
    assert.ok(replyText(turn).includes(deniedReply))
    assert.ok(!replyText(turn).includes("Tool should not run."))
    await window.page.getByText(deniedReply).first().waitFor({ timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
