import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import {
  followedView,
  replyText,
  seedConversation,
  sendFromDock,
  setAgentIdleSeconds,
  waitForTurn,
} from "../turns.ts"

const PROVENANCE_PREFIX = "Provenance: "
const ORIGIN_PREFIX = "Asked by "
const EARLIER_SPLIT = " | before that: "

export default story(
  {
    rule: "THREAD-003",
    scenario: "read-turn-reaches-the-person",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    setAgentIdleSeconds(world.gateway.namespace, 3)
    await world.server.restart()

    const client = await people.owner.app()
    const codex = world.agent("codex")
    const claude = world.agent("claude")
    const { conversationId: mainId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "earlier person message before provenance",
      abort,
    )
    const { conversationId: strangerId } = await client.conversation.create({
      agent: "codex",
    })

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, mainId)

      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Create child thread",
            call: {
              server: "nessa-agents",
              tool: "create_thread",
              arguments: { agent: "claude" },
            },
            save: "thread",
          },
          {
            do: "tool",
            title: "Send origin request to child",
            call: {
              server: "nessa-agents",
              tool: "send_message",
              arguments: {
                threadId: "${thread.threadId}",
                message: "trace provenance back to person",
              },
            },
            save: "sent",
          },
          {
            do: "tool",
            title: "Wait for child reply",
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
            do: "tool",
            title: "Close stranger thread",
            call: {
              server: "nessa-agents",
              tool: "close_thread",
              arguments: { threadId: strangerId },
            },
            save: "refused",
            keepErrors: true,
          },
          {
            do: "tool",
            title: "Close created child thread",
            call: {
              server: "nessa-agents",
              tool: "close_thread",
              arguments: { threadId: "${thread.threadId}" },
            },
            save: "closed",
          },
          {
            do: "text",
            chunks: [
              PROVENANCE_PREFIX,
              "${thread.threadId}",
              " | ",
              "${refused.error}",
              " | ",
              "${closed.closing}",
              " | ",
              "${waited.turn.reply}",
            ],
          },
          { do: "end" },
        ],
      })

      await claude.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Read origin turn chain",
            call: {
              server: "nessa-agents",
              tool: "read_turn",
              arguments: {
                threadId: "${prompt.source.conversationId}",
                executionId: "${prompt.source.executionId}",
                earlier: 3,
              },
            },
            save: "chain",
          },
          {
            do: "text",
            chunks: [
              ORIGIN_PREFIX,
              "${chain.startedBy}",
              " on ",
              "${chain.turns.0.device}",
              ": ",
              "${chain.turns.0.said}",
              EARLIER_SPLIT,
              "${chain.earlier}",
            ],
          },
          { do: "end" },
        ],
      })

      const prompt = "relay request to child thread for provenance check"
      const seen = await sendFromDock(client, mainId, dock, prompt)

      const { turn } = await waitForTurn(
        client,
        mainId,
        seen,
        prompt,
        abort,
        "provenance turn to complete",
      )
      assert.equal(turn.status, "completed")
      const said = replyText(turn)
      const match = new RegExp(
        `${PROVENANCE_PREFIX}([0-9a-f-]{36}) \\| (.*?) \\| (.*?) \\| (.*)`,
        "s",
      ).exec(said)
      assert.ok(match, `provenance reply format mismatch: ${said.slice(0, 200)}`)
      const [, childId, refused, closing, reply] = match
      assert.ok(reply.includes(`${ORIGIN_PREFIX}person on computer: ${prompt}`))

      const earlierRaw = reply.split(EARLIER_SPLIT)[1]
      const earlier = JSON.parse(earlierRaw) as readonly {
        readonly origin?: string
        readonly said?: string
      }[]
      assert.ok(Array.isArray(earlier))
      assert.equal(
        earlier.some((each) => each.origin !== "person" || each.said === prompt),
        false,
      )
      assert.ok(refused.startsWith("not_your_thread"))
      assert.equal(closing, "true")

      await waitFor(
        async () => (await followedView(client, childId, abort)).lease,
        (lease) => lease?.state === "ended" && lease.cause === "idle",
        abort,
        "closed child thread to be parked",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
