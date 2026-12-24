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
    const { conversationId: parent } = await forkChat(client, root)
    const { conversationId: child } = await forkChat(client, parent)
    const identity = await client.calls.sessions.getIdentity({ conversationId: child })
    assert.equal(identity.rootConversationId, root)
    assert.equal(identity.parentConversationId, parent)
    assert.equal(identity.delegatedBy, undefined)
    const page = await client.calls.sessions.getTranscript({ conversationId: child })
    assert.equal(page.rootConversationId, root)
    assert.equal(page.parentConversationId, parent)
    assert.equal(page.turns[0].said, "Initial plan")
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
          chunks: ["${identity.conversationId} found ", "${hits.turns.0.said}"],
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
    const tools = await client.calls.sessions.searchTranscript({
      conversationId: child,
      query: "look up previous turns",
    })
    assert.ok(
      tools.turns[0].tools?.some((tool) => tool.title === "Look up previous turns"),
    )
    assert.deepEqual(
      (
        await client.calls.sessions.searchTranscript({
          conversationId: root,
          query: prompt,
        })
      ).turns,
      [],
    )
  },
)
