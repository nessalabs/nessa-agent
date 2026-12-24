import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  followedView,
  replyText,
  seedConversation,
  sendFromDock,
  setAgentIdleSeconds,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "TURN-005",
    scenario: "closed-thread-parked-then-answered",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    setAgentIdleSeconds(world.gateway.namespace, 3)
    await world.server.restart()

    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed closed-thread conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Close own thread",
            call: { server: "nessa-agents", tool: "close_thread", arguments: {} },
            save: "closed",
          },
          { do: "text", chunks: ["Closing this thread: ", "${closed}"] },
          { do: "end" },
        ],
      })
      const closingPrompt = "close this thread once the turn ends"
      const seenClosing = await sendFromDock(client, conversationId, dock, closingPrompt)
      const { turn: closingTurn } = await waitForTurn(
        client,
        conversationId,
        seenClosing,
        closingPrompt,
        abort,
        "close_thread turn to complete",
      )
      assert.equal(closingTurn.status, "completed")
      assert.ok(replyText(closingTurn).includes("Closing this thread:"))
      await window.page
        .getByText("Closing this thread:")
        .first()
        .waitFor({ timeout: STEP_MS })

      const parked = await waitFor(
        async () => (await followedView(client, conversationId, abort)).lease,
        (lease) => lease?.state === "ended" && lease.cause === "idle",
        abort,
        "closed thread to park even while shown in window",
      )
      assert.ok(parked)

      await client.sessions.get({ sessionId: conversationId })
      const parkedAgain = await waitFor(
        async () => (await followedView(client, conversationId, abort)).lease,
        (lease) =>
          lease?.state === "ended" &&
          lease.cause === "idle" &&
          (lease.revision ?? 0) > (parked.revision ?? 0),
        abort,
        "closed thread opened by a read to park again",
      )
      assert.ok(parkedAgain)

      const reopenReply = "Reopened after close_thread."
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [reopenReply] }, { do: "end" }],
      })
      const nextPrompt = "reopen closed thread with a new message"
      const seenNext = await sendFromDock(client, conversationId, dock, nextPrompt)
      const { view: reopened, turn: nextTurn } = await waitForTurn(
        client,
        conversationId,
        seenNext,
        nextPrompt,
        abort,
        "follow-up message to reopen closed thread",
      )
      assert.equal(nextTurn.status, "completed")
      assert.ok(replyText(nextTurn).includes(reopenReply))
      await window.page.getByText(reopenReply).first().waitFor({ timeout: STEP_MS })
      assert.equal(reopened.lease?.state, "live")
      assert.ok((reopened.lease?.revision ?? 0) > (parkedAgain.revision ?? 0))
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
