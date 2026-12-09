import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { answerReviewCard, openChat, pickModel } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

type CatalogModel = {
  readonly modelId: string
  readonly provider: string
  readonly displayName: string
}

const catalog = JSON.parse(
  readFileSync(
    resolve(import.meta.dirname, "../../../../crates/nessa-sdk/data/models.json"),
    "utf8",
  ),
) as { readonly models: readonly CatalogModel[] }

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

    const before = await client.conversation.read(conversationId)
    const current = catalog.models.find((m) => m.modelId === before.runtime?.model)
    assert.ok(current, `catalog must list ${before.runtime?.model}`)
    const target = catalog.models.find(
      (m) => m.provider === current.provider && m.modelId !== current.modelId,
    )
    assert.ok(target, `catalog must list a second model for ${current.provider}`)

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
          (await client.conversation.read(conversationId)).permissions?.length ?? 0,
        (count) => count > 0,
        abort,
        "original review to open before staging model",
      )

      const draft = "message that applies staged model"
      const box = dock.getByRole("textbox", { name: "Message" })
      await box.fill(draft)
      await pickModel(window.page, dock, target.displayName)

      const staged = await client.conversation.read(conversationId)
      assert.equal(staged.runtime?.model, current.modelId)
      assert.equal(staged.modelChange, undefined)
      assert.equal(await box.inputValue(), draft)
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
      assert.equal(await box.inputValue(), draft)

      await codex.queueTurn({
        steps: [
          { do: "text", chunks: ["Ran on model: ", "${configuration.model}"] },
          { do: "end" },
        ],
      })
      const seenNext = await sendFromDock(client, conversationId, dock, draft)
      await waitFor(
        async () => {
          const view = await client.conversation.read(conversationId)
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
