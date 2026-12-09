import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, sendFromDock, waitForTurn } from "../turns.ts"

const AWAITED_PREFIX = "Awaited "

export default story(
  {
    rule: "THREAD-002",
    scenario: "subscribe-takes-the-reply",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const created = await client.conversation.create({ agent: "codex" })
    const parentId = created.conversationId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["seed reply"] }, { do: "end" }],
    })
    const seedPrompt = "seed before await"
    await client.conversation.submit(client.conversation.prepare(parentId, seedPrompt))
    const seed = await waitForTurn(
      client,
      parentId,
      new Set(),
      seedPrompt,
      abort,
      "the seed turn to complete",
    )
    assert.equal(seed.turn.status, "completed")

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, parentId)

    await world.agent("codex").queueTurn({
      steps: [
        {
          do: "tool",
          title: "create_thread",
          call: { server: "nessa-agents", tool: "create_thread", arguments: {} },
          save: "thread",
        },
        {
          do: "tool",
          title: "send_message",
          call: {
            server: "nessa-agents",
            tool: "send_message",
            arguments: {
              threadId: "${thread.threadId}",
              message: "awaited work for child",
            },
          },
          save: "sent",
        },
        {
          do: "tool",
          title: "subscribe",
          call: {
            server: "nessa-agents",
            tool: "subscribe",
            arguments: {
              threadId: "${thread.threadId}",
              executionId: "${sent.executionId}",
            },
          },
          save: "waited",
        },
        {
          do: "text",
          chunks: [AWAITED_PREFIX, "${thread.threadId}", ": ", "${waited.turn.reply}"],
        },
        { do: "end" },
      ],
    })

    const awaitPrompt = "wait for child reply via subscribe"
    const seenBeforeAwait = await sendFromDock(client, parentId, dock, awaitPrompt)
    const awaited = await waitForTurn(
      client,
      parentId,
      seenBeforeAwait,
      awaitPrompt,
      abort,
      "the subscribe turn to complete",
    )
    assert.equal(awaited.turn.status, "completed")
    const said = replyText(awaited.turn)
    const match = new RegExp(`${AWAITED_PREFIX}([0-9a-f-]+): (.*)`, "s").exec(said)
    assert.ok(match !== null, `unexpected await reply: ${said}`)
    const childId = match[1]
    assert.ok(
      match[2].includes("Mock reply."),
      `subscribe did not return the child's reply: ${match[2]}`,
    )
    await window.page.getByText("Mock reply.").first().waitFor({ timeout: STEP_MS })

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["quiet after await"] }, { do: "end" }],
    })
    const followUpPrompt = "confirm no trailing report"
    const seenBeforeFollowUp = await sendFromDock(client, parentId, dock, followUpPrompt)
    const followUp = await waitForTurn(
      client,
      parentId,
      seenBeforeFollowUp,
      followUpPrompt,
      abort,
      "the follow-up turn after subscribe to complete",
    )
    assert.equal(followUp.turn.status, "completed")
    assert.equal(
      followUp.view.messages.some(
        (each) =>
          !seenBeforeAwait.has(each.executionId) &&
          each.userText.startsWith("[Thread report]") &&
          each.userText.includes(childId),
      ),
      false,
      "a report followed a reply already claimed by subscribe",
    )
    assert.deepEqual(window.errors(), [])
  },
)
