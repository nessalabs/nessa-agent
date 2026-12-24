import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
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

const PARK_IDLE_SECONDS = 3
const PARK_PROBE_GAP_MS = (PARK_IDLE_SECONDS + 4) * 1000

export default story(
  {
    rule: "TURN-005",
    scenario: "parked-then-answered",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    setAgentIdleSeconds(world.gateway.namespace, PARK_IDLE_SECONDS)
    await world.server.restart()

    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed idle-park conversation",
      abort,
    )
    const before = await client.sessions.get({ sessionId: conversationId })
    const beforeRevision = before.lease?.revision ?? 0

    const timer = realTimer()
    const parked = await waitFor(
      async () => {
        await timer.sleep(PARK_PROBE_GAP_MS, abort)
        if (abort.aborted) return undefined
        return (await followedView(client, conversationId, abort)).lease
      },
      (lease) => lease?.state === "ended" && lease.cause === "idle",
      abort,
      "unwatched idle conversation to park",
    )
    assert.ok(parked)

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)
      const afterReply = "Answered after idle parking."
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [afterReply] }, { do: "end" }],
      })
      const secondPrompt = "wake parked conversation with next message"
      const seen = await sendFromDock(client, conversationId, dock, secondPrompt)
      const { view: after, turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        secondPrompt,
        abort,
        "message sent to parked conversation to complete",
      )
      assert.equal(turn.status, "completed")
      assert.ok(replyText(turn).includes(afterReply))
      await window.page.getByText(afterReply).first().waitFor({ timeout: STEP_MS })
      assert.equal(after.lease?.state, "live")
      assert.ok((after.lease?.revision ?? 0) > beforeRevision)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
