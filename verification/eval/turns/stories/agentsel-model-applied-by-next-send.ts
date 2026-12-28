import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { answerReviewCard, openChat, pickModel } from "../pages/chat.ts"
import { listedModels, otherModel } from "../pages/listed-models.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"
import { messageText } from "../../desktop/pages/composer.ts"

export default story(
  {
    rule: "AGENTSEL-002",
    scenario: "model-applied-by-next-send",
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
      "seed model-choice conversation",
      abort,
      "ask",
    )

    const before = await client.sessions.get({ sessionId: conversationId })
    const listed = await listedModels(client)
    const current = listed.find(
      (m) => m.agent === "codex" && m.modelId === before.runtime?.model,
    )
    assert.ok(current, `the gateway must list ${before.runtime?.model}`)
    const target = otherModel(listed, current)
    assert.ok(target, `the gateway must list a second model for ${current.agent}`)

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: "Report the rows",
            kind: "execute",
            rawInput: { command: "echo rows" },
            allow: [{ do: "text", chunks: ["Allowed before model switch."] }],
            deny: [{ do: "text", chunks: ["Denied."] }],
          },
          { do: "end" },
        ],
      })
      const reviewPrompt = "trigger review before staging model"
      const seenReview = await sendFromDock(client, conversationId, dock, reviewPrompt)
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).permissions
            ?.length ?? 0,
        (count) => count > 0,
        abort,
        "original review to open before staging model",
      )

      const draft = "message that applies staged model"
      const box = dock.getByRole("textbox", { name: "Message" })
      await box.fill(draft)
      await pickModel(window.page, dock, target.displayName)

      const staged = await client.sessions.get({ sessionId: conversationId })
      assert.equal(staged.runtime?.model, current.modelId)
      assert.equal(staged.modelChange, undefined)
      assert.equal(await messageText(box), draft)
      assert.equal(
        await dock.getByRole("button", { name: "Stop", exact: true }).count(),
        1,
      )

      await answerReviewCard(
        client,
        window.page,
        conversationId,
        "allow",
        abort,
        "Report the rows",
      )
      await waitForTurn(
        client,
        conversationId,
        seenReview,
        reviewPrompt,
        abort,
        "original review turn to complete",
      )
      assert.equal(await messageText(box), draft)

      await codex.queueTurn({
        steps: [
          { do: "text", chunks: ["Ran on model: ", "${configuration.model}"] },
          { do: "end" },
        ],
      })
      const seenNext = await sendFromDock(client, conversationId, dock, draft)
      await waitFor(
        async () => {
          const view = await client.sessions.get({ sessionId: conversationId })
          return view.runtime?.model === target.modelId && view.modelChange === undefined
        },
        (applied) => applied,
        abort,
        "staged model to apply on next send",
      )
      const { turn } = await waitForTurn(
        client,
        conversationId,
        seenNext,
        draft,
        abort,
        "next turn on staged model to complete",
      )
      assert.equal(turn.status, "completed")
      assert.ok(replyText(turn).includes(`Ran on model: ${target.modelId}`))
      await window.page
        .getByText(`Ran on model: ${target.modelId}`)
        .first()
        .waitFor({ timeout: STEP_MS })
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
