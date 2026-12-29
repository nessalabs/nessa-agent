import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, sendFromDock, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const AWAITED_PREFIX = "Awaited "
const CHILD_REPLY = "Child reply."
const CHILD_WORKS_MS = 3_000

export default story(
  {
    rule: "THREAD-002",
    scenario: "subscribe-takes-the-reply",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const created = await newChat(client, { agent: "codex" })
    const parentId = created.sessionId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["seed reply"] }, { do: "end" }],
    })
    const seedPrompt = "seed before await"
    await sendText(client, parentId, seedPrompt)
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
          call: {
            server: "nessa-agents",
            tool: "create_thread",
            arguments: { agent: "claude", message: "awaited work for child" },
          },
          save: "thread",
        },
        {
          do: "tool",
          title: "subscribe",
          call: {
            server: "nessa-agents",
            tool: "subscribe",
            arguments: {
              threadId: "${thread.threadId}",
              executionId: "${thread.executionId}",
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
    await world.agent("claude").queueTurn({
      steps: [
        { do: "pause", ms: CHILD_WORKS_MS },
        { do: "text", chunks: [CHILD_REPLY] },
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
      match[2].includes(CHILD_REPLY),
      `subscribe did not return the child's reply: ${match[2]}`,
    )
    await window.page.getByText(CHILD_REPLY).first().waitFor({ timeout: STEP_MS })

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
          !seenBeforeAwait.has(each.turnId) &&
          each.userText.startsWith("[Thread report]") &&
          each.userText.includes(childId),
      ),
      false,
      "a report followed a reply already claimed by subscribe",
    )
    assert.deepEqual(window.errors(), [])
  },
)
