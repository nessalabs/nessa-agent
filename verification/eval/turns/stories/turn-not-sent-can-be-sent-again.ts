import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  leaveUnsent,
  replyText,
  seedConversation,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "TURN-018",
    scenario: "not-sent-can-be-sent-again",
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
      "seed not-sent conversation",
      abort,
    )
    const { waiting, nextReply } = await leaveUnsent(client, codex, conversationId, abort)

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)
      const row = window.page
        .locator('[data-role="user"]', { hasText: waiting })
        .locator("[data-message-not-sent]")
      await row.waitFor({ state: "visible", timeout: STEP_MS })
      assert.match((await row.innerText()).trim(), /^Not sent\s*·\s*Send again$/)
      await window.page.getByText(nextReply).first().waitFor({ timeout: STEP_MS })

      const again = "Answered the message sent again."
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [again] }, { do: "end" }],
      })
      const before = await client.sessions.get({ sessionId: conversationId })
      const seen = new Set(before.messages.map((each) => each.turnId))
      await row.getByRole("button", { name: "Send again" }).click({ timeout: STEP_MS })
      const sent = await waitForTurn(
        client,
        conversationId,
        seen,
        waiting,
        abort,
        "the message sent again to be answered",
      )
      assert.equal(sent.turn.status, "completed")
      assert.equal(replyText(sent.turn), again)
      await window.page.getByText(again).first().waitFor({ timeout: STEP_MS })
      await dock.waitFor({ state: "visible", timeout: STEP_MS })
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
