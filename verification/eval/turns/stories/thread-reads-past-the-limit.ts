import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { replyText, seedConversation, waitForTurn } from "../turns.ts"
import { sendText } from "../../src/client-steps.ts"

const WATCH_CALLS = 12
const WATCHED_PREFIX = "Watched: "

export default story(
  {
    rule: "THREAD-005",
    scenario: "reads-past-the-limit",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId, firstTurn } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed watch-limit conversation",
      abort,
    )

    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Create watched thread",
          call: {
            server: "nessa-agents",
            tool: "create_thread",
            arguments: { message: "watched work" },
          },
          save: "thread",
        },
        {
          do: "tool",
          title: "Subscribe past capacity",
          call: {
            server: "nessa-agents",
            tool: "subscribe",
            arguments: { threadId: "${thread.threadId}", waitMs: 1500 },
          },
          save: "watched",
          times: WATCH_CALLS,
        },
        {
          do: "tool",
          title: "Subscribe again after burst",
          call: {
            server: "nessa-agents",
            tool: "subscribe",
            arguments: { threadId: "${thread.threadId}", replay: true, limit: 10 },
          },
          save: "again",
        },
        { do: "text", chunks: [WATCHED_PREFIX, "${watched}"] },
        { do: "end" },
      ],
    })

    const prompt = "subscribe past per-conversation capacity"
    await sendText(client, conversationId, prompt)
    const { turn } = await waitForTurn(
      client,
      conversationId,
      new Set([firstTurn.executionId]),
      prompt,
      abort,
      "watch capacity turn to complete",
    )
    assert.equal(turn.status, "completed")
    const said = replyText(turn)
    const at = said.indexOf(WATCHED_PREFIX)
    assert.ok(at >= 0, `watch turn reply missing prefix: ${said.slice(0, 120)}`)

    const results = JSON.parse(said.slice(at + WATCHED_PREFIX.length)) as readonly ({
      readonly error?: string
    } | null)[]
    assert.equal(results.length, WATCH_CALLS)
    const refused = results.filter(
      (each): each is { readonly error: string } => typeof each?.error === "string",
    )
    const waited = results.filter((each) => !each?.error)
    assert.ok(waited.length > 0, "some reads must wait and succeed")
    assert.ok(
      refused.some((each) => each.error === "subscription_capacity"),
      `expected subscription_capacity among ${JSON.stringify(refused)}`,
    )
    for (const each of refused) {
      assert.ok(
        each.error === "subscription_capacity" || each.error === "call_refused",
        `unexpected refusal: ${each.error}`,
      )
    }
  },
)
