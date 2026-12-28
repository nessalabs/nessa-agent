import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { sendText } from "../../src/client-steps.ts"
import { replyText, seedConversation, waitForTurn } from "../turns.ts"

const server = "nessa-agents"
const tool = "search_transcript"

export default story(
  {
    rule: "REVIEW-011",
    scenario: "own-history-read-asks-nothing",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { permissionTargets } = await import("@nessa/client/internal")
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "The code word is heron",
      abort,
      "ask",
    )

    const asking = async (prompt: string, asked: Record<string, string>) => {
      await claude.queueTurn({
        steps: [
          {
            do: "permission",
            title: "Search the chat",
            call: { server, tool, arguments: asked },
            allow: [{ do: "text", chunks: ["Allowed. "] }],
            deny: [{ do: "text", chunks: ["Denied. "] }],
          },
          {
            do: "tool",
            title: "Search the chat",
            call: { server, tool, arguments: { query: "HERON", before: 1 } },
            save: "hits",
          },
          { do: "text", chunks: ["${hits.items.0.said}"] },
          { do: "end" },
        ],
      })
      await sendText(client, conversationId, prompt)
    }

    const own = "what was the code word?"
    await asking(own, { query: "HERON" })
    const { turn } = await waitForTurn(
      client,
      conversationId,
      new Set(),
      own,
      abort,
      "the agent to read its own chat with nobody answering",
    )
    assert.equal(replyText(turn), "Allowed. The code word is heron")

    const other = "what does the other chat say?"
    await asking(other, { query: "HERON", threadId: randomUUID() })
    const waiting = await waitFor(
      async () =>
        (await client.sessions.get({ sessionId: conversationId })).permissions?.[0],
      (found) => found !== undefined,
      abort,
      "the search of another chat to ask",
    )
    assert.ok(waiting)
    const review = await client.chat.readReview({
      sessionId: conversationId,
      reviewId: waiting.reviewId,
    })
    const [target] = permissionTargets({
      sessionId: conversationId,
      permissions: [review],
    })
    const deny = review.options.find((option) => option.effect === "deny")
    assert.ok(target && deny)
    await client.chat.answerReview(target, deny.id)
    const refused = await waitForTurn(
      client,
      conversationId,
      new Set(),
      other,
      abort,
      "the denied turn to end",
    )
    assert.match(replyText(refused.turn), /^Denied\. /)
  },
)
