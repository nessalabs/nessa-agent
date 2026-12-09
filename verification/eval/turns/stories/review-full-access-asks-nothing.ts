import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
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
    rule: "REVIEW-001",
    scenario: "full-access-asks-nothing",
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
      "seed full-access conversation",
      abort,
      "full",
    )

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    const allowedReply = "Ran under full access without asking."
    await codex.queueTurn({
      steps: [
        {
          do: "permission",
          title: "Report the rows",
          kind: "execute",
          rawInput: { command: "echo rows" },
          allow: [{ do: "text", chunks: [allowedReply] }],
          deny: [{ do: "text", chunks: ["Should not deny."] }],
        },
        { do: "end" },
      ],
    })

    const prompt = "run tool under full access"
    const seen = await sendFromDock(client, conversationId, dock, prompt)
    const { view, turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "full-access turn to complete without asking",
    )
    assert.equal(turn.status, "completed")
    assert.equal(view.permissions?.length ?? 0, 0)
    assert.ok(replyText(turn).includes(allowedReply))
    await window.page.getByText(allowedReply).first().waitFor({ timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
