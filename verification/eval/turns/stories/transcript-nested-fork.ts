import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { replyText, seedConversation, waitForTurn } from "../turns.ts"
import { forkChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "HIST-004",
    scenario: "transcript-nested-fork",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const { conversationId: root } = await seedConversation(
      client,
      (turn) => agent.queueTurn(turn),
      "codex",
      "Initial plan",
      abort,
    )
    const { sessionId: parent } = await forkChat(client, root)
    const { sessionId: child } = await forkChat(client, parent)
    const identity = await client.sessions.getIdentity({ sessionId: child })
    assert.equal(identity.rootSessionId, root)
    assert.equal(identity.parentSessionId, parent)
    assert.equal(identity.delegatedBy, undefined)
    const page = await client.sessions.getTranscript({ sessionId: child })
    assert.equal(page.rootSessionId, root)
    assert.equal(page.parentSessionId, parent)
    assert.equal(page.items[0].said, "Initial plan")
    const prompt = "What was the original plan?"
    await agent.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Inspect session",
          call: { server: "nessa-agents", tool: "whoami", arguments: {} },
          save: "identity",
        },
        {
          do: "tool",
          title: "Look up previous turns",
          call: {
            server: "nessa-agents",
            tool: "search_transcript",
            arguments: { query: "initial PLAN", before: 1 },
          },
          save: "hits",
        },
        {
          do: "text",
          chunks: ["${identity.sessionId} found ", "${hits.items.0.said}"],
        },
        { do: "end" },
      ],
    })
    await sendText(client, child, prompt)
    const { turn } = await waitForTurn(
      client,
      child,
      new Set(),
      prompt,
      abort,
      "the fork to read its copied turns",
    )
    assert.equal(replyText(turn), `${child} found Initial plan`)
    const tools = await client.sessions.searchTranscript({
      sessionId: child,
      query: "look up previous turns",
    })
    assert.ok(
      tools.items[0].tools?.some((tool) => tool.title === "Look up previous turns"),
    )
    assert.deepEqual(
      (
        await client.sessions.searchTranscript({
          sessionId: root,
          query: prompt,
        })
      ).items,
      [],
    )
  },
)
