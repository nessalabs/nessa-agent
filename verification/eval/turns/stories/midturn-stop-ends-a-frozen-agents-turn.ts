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
    rule: "MIDTURN-010",
    scenario: "stop-ends-a-frozen-agents-turn",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed frozen-agent conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    const waiting = "About to freeze."
    await claude.queueTurn({
      steps: [
        { do: "text", chunks: [waiting] },
        { do: "run", script: "kill -STOP $PPID" },
        { do: "text", chunks: ["Not frozen."] },
        { do: "wait-cancel" },
      ],
    })
    const frozenPrompt = "turn whose agent freezes"
    const seen = await sendFromDock(client, conversationId, dock, frozenPrompt)
    await window.page.getByText(waiting).first().waitFor({ timeout: STEP_MS })

    await dock
      .getByRole("button", { name: "Stop", exact: true })
      .click({ timeout: STEP_MS })
    const stopped = await waitForTurn(
      client,
      conversationId,
      seen,
      frozenPrompt,
      abort,
      "the frozen agent's turn to end on Stop",
    )
    assert.equal(stopped.turn.status, "cancelled")
    assert.ok(!replyText(stopped.turn).includes("Not frozen."))

    const nextReply = "Answered by a fresh agent."
    await claude.queueTurn({
      steps: [{ do: "text", chunks: [nextReply] }, { do: "end" }],
    })
    const nextPrompt = "next message after the frozen agent"
    const seenNext = await sendFromDock(client, conversationId, dock, nextPrompt)
    const next = await waitForTurn(
      client,
      conversationId,
      seenNext,
      nextPrompt,
      abort,
      "the turn after the frozen agent's to complete",
    )
    assert.equal(next.turn.status, "completed")
    assert.ok(replyText(next.turn).includes(nextReply))
    await window.page.getByText(nextReply).first().waitFor({ timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
