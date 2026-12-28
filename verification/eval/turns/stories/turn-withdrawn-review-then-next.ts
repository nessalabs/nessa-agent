import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, isEnded, sendFromDock, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "TURN-010",
    scenario: "withdrawn-review-then-next",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { permissionTargets } = await import("@nessa/client/internal")
    const created = await newChat(client, { agent: "codex" })
    const conversationId = created.sessionId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["before withdrawal"] }, { do: "end" }],
    })
    const firstText = "first turn before withdrawn review"
    await sendText(client, conversationId, firstText)
    const first = await waitForTurn(
      client,
      conversationId,
      new Set(),
      firstText,
      abort,
      "the initial turn to complete",
    )
    assert.equal(first.turn.status, "completed")

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    await world.agent("codex").queueTurn({
      steps: [
        {
          do: "permission",
          title: "Run guarded check",
          kind: "execute",
          rawInput: { command: "echo guarded" },
        },
        { do: "end" },
      ],
    })
    const askPrompt = "trigger review to withdraw"
    const seenBeforeAsk = await sendFromDock(client, conversationId, dock, askPrompt)

    const asking = await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      (view) => (view.permissions?.length ?? 0) > 0,
      abort,
      "the agent to ask for a review",
    )
    const entry = asking.permissions?.[0]
    assert.ok(entry, "an open review entry must be present")
    const detail = await client.chat.readReview({
      sessionId: conversationId,
      reviewId: entry.reviewId,
    })
    const [target] = permissionTargets({
      sessionId: conversationId,
      permissions: [detail],
    })
    assert.ok(target, "an open review target must be present")

    await client.chat.cancelReview(target, "withdrawn by eval")
    await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      (view) =>
        view.messages.some(
          (turn) =>
            !seenBeforeAsk.has(turn.turnId) &&
            turn.userText === askPrompt &&
            isEnded(turn.status),
        ),
      abort,
      "the turn whose review was withdrawn to end",
    )

    for (const round of [1, 2]) {
      const reply = `answered after withdrawal ${round}`
      await world.agent("codex").queueTurn({
        steps: [{ do: "text", chunks: [reply] }, { do: "end" }],
      })
      const nextPrompt = `message after withdrawal ${round}`
      const seenBefore = await sendFromDock(client, conversationId, dock, nextPrompt)
      const next = await waitForTurn(
        client,
        conversationId,
        seenBefore,
        nextPrompt,
        abort,
        `follow-up message ${round} after withdrawal to complete`,
      )
      assert.equal(next.turn.status, "completed")
      await window.page.getByText(reply).first().waitFor({ timeout: STEP_MS })
      const drawn = await window.page
        .locator('[data-role="user"]', { hasText: nextPrompt })
        .count()
      assert.equal(drawn, 1, `message ${round} after withdrawal must be drawn once`)
    }
    assert.deepEqual(window.errors(), [])
  },
)
