import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { waitForTurn } from "../turns.ts"
import { newChat, preparedMessage, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "TURN-007",
    scenario: "resend-after-settle",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const created = await newChat(client, { agent: "codex" })
    const conversationId = created.conversationId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["earlier answer"] }, { do: "end" }],
    })
    const earlierText = "earlier message before resend"
    const earlier = await sendText(client, conversationId, earlierText)
    const firstSettled = await waitForTurn(
      client,
      conversationId,
      new Set(),
      earlierText,
      abort,
      "the earlier turn to complete",
    )
    assert.equal(firstSettled.turn.status, "completed")
    assert.equal(firstSettled.turn.executionId, earlier.executionId)

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["retried answer"] }, { do: "end" }],
    })
    const retriedText = "prepared message sent twice"
    const prepared = await preparedMessage(conversationId, retriedText)
    const submitted = await client.chat.send(prepared)
    const settled = await waitForTurn(
      client,
      conversationId,
      new Set([earlier.executionId]),
      retriedText,
      abort,
      "the prepared submission's turn to complete",
    )
    assert.equal(settled.turn.status, "completed")
    assert.equal(settled.turn.executionId, submitted.executionId)

    const again = await client.chat.send(prepared)
    assert.equal(
      again.executionId,
      submitted.executionId,
      "resubmitting a settled request id must return the original executionId",
    )

    const view = await client.calls.sessions.get({ conversationId })
    const matching = view.messages.filter((each) => each.userText === retriedText)
    assert.equal(matching.length, 1, "the conversation must hold the resent message once")
  },
)
