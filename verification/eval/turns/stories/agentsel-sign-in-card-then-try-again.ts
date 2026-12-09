import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  isEnded,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "AGENTSEL-006",
    scenario: "sign-in-card-then-try-again",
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
      "seed sign-in-card conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({ steps: [{ do: "sign-in-expired" }] })
      const refusedPrompt = "turn refused for expired sign-in"
      const seen = await sendFromDock(client, conversationId, dock, refusedPrompt)
      const { view, turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        refusedPrompt,
        abort,
        "expired sign-in turn to settle as failed",
      )
      assert.equal(turn.status, "failed")
      assert.equal(turn.authenticationRequired, true)
      assert.equal(turn.error, undefined)
      assert.equal(
        view.messages.filter((each) => each.userText === refusedPrompt).length,
        1,
      )
      if (view.lease?.environment !== undefined) {
        assert.equal(view.lease.environment, "here")
      }

      await window.page
        .getByText("Your Codex login expired")
        .first()
        .waitFor({ timeout: STEP_MS })
      assert.equal(await window.page.locator(".provider-sign-in").count(), 1)
      const tryAgain = window.page.locator(".provider-sign-in button.is-quiet")
      assert.equal(await tryAgain.count(), 1)
      assert.equal(await tryAgain.textContent(), "Try again")
      const signInButton = window.page.locator(".provider-sign-in [data-action=sign-in]")
      assert.equal(await signInButton.count(), 1)
      assert.equal(await signInButton.textContent(), "Sign in to Codex")

      await codex.queueTurn({ steps: [{ do: "auth-required" }] })
      await tryAgain.click({ timeout: STEP_MS })

      const retried = await waitFor(
        async () => {
          const current = await client.conversation.read(conversationId)
          const copies = current.messages.filter(
            (each) =>
              each.userText === refusedPrompt && each.executionId !== turn.executionId,
          )
          return copies.length > 0 && isEnded(copies[0].status) ? copies : undefined
        },
        (found) => found !== undefined,
        abort,
        "Try again to send refused message once as a new turn",
      )
      assert.ok(retried)
      assert.equal(retried.length, 1)
      assert.notEqual(retried[0].retried, true)
      assert.equal(retried[0].authenticationRequired, true)
      await waitFor(
        () => window.page.locator(".provider-sign-in").count(),
        (count) => count === 1,
        abort,
        "exactly one sign-in card to remain after Try again",
      )

      const nextReply = "Answered after sign-in recovery."
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [nextReply] }, { do: "end" }],
      })
      const nextPrompt = "follow-up message retires sign-in card"
      const seenNext = await sendFromDock(client, conversationId, dock, nextPrompt)
      const { turn: recovered } = await waitForTurn(
        client,
        conversationId,
        seenNext,
        nextPrompt,
        abort,
        "follow-up turn after sign-in refusal to complete",
      )
      assert.equal(recovered.status, "completed")
      assert.ok(replyText(recovered).includes(nextReply))
      await window.page.getByText(nextReply).first().waitFor({ timeout: STEP_MS })
      await waitFor(
        () => window.page.locator(".provider-sign-in").count(),
        (count) => count === 0,
        abort,
        "sign-in card to retire once next message completes",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
