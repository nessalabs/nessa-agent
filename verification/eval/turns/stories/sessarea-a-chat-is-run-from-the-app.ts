import assert from "node:assert/strict"
import type { ExecutionTarget } from "@nessa/client/internal"
import { preparedMessage } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { listedModels, otherModel } from "../pages/listed-models.ts"
import { seedConversation, waitForTurn } from "../turns.ts"

const code = (error: unknown) => (error as { readonly code?: unknown }).code

export default story(
  {
    rule: "SESSAREA-034",
    scenario: "a-chat-is-run-from-the-app",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const chats = client.sessions
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "a chat whose turns wait",
      abort,
      "ask",
    )

    assert.equal(
      (await chats.setApprovalMode({ sessionId: conversationId, mode: "auto" })).mode,
      "auto",
    )
    assert.equal((await chats.get({ sessionId: conversationId })).approvalMode, "auto")
    await assert.rejects(chats.startFresh({ sessionId: conversationId }), (error) => {
      assert.equal(code(error), "invalid_request")
      return true
    })

    const seen = new Set(
      (await chats.get({ sessionId: conversationId })).messages.map(
        (each) => each.turnId,
      ),
    )
    await claude.queueTurn({ steps: [{ do: "pause", ms: 8_000 }, { do: "end" }] })
    const sent = async (text: string) => {
      const message = await preparedMessage(conversationId, text)
      await client.chat.send(message)
      return message.target
    }
    await sent("take your time")
    await waitFor(
      () => chats.get({ sessionId: conversationId }),
      (view) => view.messages.some((each) => each.status === "running"),
      abort,
      "the slow turn to run",
    )
    const [first, second, third] = [
      await sent("turn-first"),
      await sent("turn-second"),
      await sent("turn-third"),
    ]
    const order = async (...turns: ExecutionTarget[]) =>
      (
        await chats.reorderTurns({
          sessionId: conversationId,
          turnIds: turns.map((turn) => turn.executionId),
        })
      ).outcome
    assert.equal(await order(third, second, first), "applied")
    assert.equal(await order(third, second, first), "unchanged")
    assert.equal(await order(third), "queue_changed")
    assert.equal((await chats.removeTurn(second)).applied, true)
    assert.equal((await chats.removeTurn(second)).applied, false)

    await waitForTurn(client, conversationId, seen, "turn-first", abort, "the last turn")
    const heard = (await claude.frames())
      .filter((each) => each.direction === "received")
      .map((each) => JSON.stringify(each.frame))
      .filter((frame) => frame.includes('"session/prompt"'))
      .flatMap((frame) => /turn-(first|second|third)/.exec(frame)?.[0] ?? [])
    assert.deepEqual(heard, ["turn-third", "turn-first"])

    const listed = await listedModels(client)
    const model = (await chats.get({ sessionId: conversationId })).runtime?.model
    const other = otherModel(
      listed,
      listed.find((row) => row.agent === "claude" && row.modelId === model),
    )
    assert.ok(other, "the gateway lists a second model")
    const chosen = await chats.setModel({
      sessionId: conversationId,
      model: other.modelId,
    })
    assert.equal(chosen.model, other.modelId)
    assert.equal(
      (await chats.get({ sessionId: conversationId })).runtime?.model,
      other.modelId,
    )
    await assert.rejects(
      chats.setModel({ sessionId: conversationId, model: other.modelId }),
      (error) => {
        assert.equal(code(error), "model_change_not_applied")
        return true
      },
    )

    assert.equal((await chats.close({ sessionId: conversationId })).applied, true)
    assert.equal(
      (await chats.get({ sessionId: conversationId })).sessionId,
      conversationId,
    )
  },
)
