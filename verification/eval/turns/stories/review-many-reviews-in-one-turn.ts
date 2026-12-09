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

const REVIEW_COUNT = 20

export default story(
  {
    rule: "REVIEW-002",
    scenario: "many-reviews-in-one-turn",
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
      "seed many-reviews conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    const finalReply = "All 20 reviews answered."
    await codex.queueTurn({
      steps: [
        ...Array.from({ length: REVIEW_COUNT }, (_, index) => ({
          do: "permission",
          title: `Review ${index + 1} of ${REVIEW_COUNT}`,
          kind: "execute",
          rawInput: { command: `echo review-${index + 1}` },
          allow: [],
          deny: [],
        })),
        { do: "text", chunks: [finalReply] },
        { do: "end" },
      ],
    })

    const prompt = "run twenty reviews in one turn"
    const seen = await sendFromDock(client, conversationId, dock, prompt)
    for (let index = 1; index <= REVIEW_COUNT; index += 1) {
      await answerReviewCard(
        client,
        window.page,
        conversationId,
        "allow",
        abort,
        `Review ${index} of ${REVIEW_COUNT}`,
      )
    }

    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "turn with 20 reviews to complete",
    )
    assert.equal(turn.status, "completed")
    assert.ok(replyText(turn).includes(finalReply))
    await window.page.getByText(finalReply).first().waitFor({ timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
