import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { sendText } from "../../src/client-steps.ts"
import { replyText, seedConversation, waitForTurn } from "../turns.ts"

const server = "nessa-workflows"
const tool = "schedule_message"
const SOON_MS = 6_000

export default story(
  {
    rule: "OWNCALL-003",
    scenario: "unattended-turn-asks",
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
      "Hello",
      abort,
      "ask",
    )
    const timer = (text: string) => ({
      text,
      at: new Date(Math.round(world.clock.wallNow()) + SOON_MS).toISOString(),
    })
    const asks = (asked: Record<string, unknown>) => ({
      do: "permission",
      title: "Set a timer",
      call: { server, tool, arguments: asked },
      allow: [{ do: "text", chunks: ["Allowed. "] }],
      deny: [{ do: "text", chunks: ["Denied. "] }],
    })

    const request = "Set me a timer"
    const wake = "Time is up"
    const first = timer(wake)
    await claude.queueTurn({
      steps: [
        asks(first),
        {
          do: "tool",
          title: "Set a timer",
          call: { server, tool, arguments: first },
          save: "set",
        },
        { do: "text", chunks: ["Your timer is set."] },
        { do: "end" },
      ],
    })
    await sendText(client, conversationId, request)
    const { turn } = await waitForTurn(
      client,
      conversationId,
      new Set(),
      request,
      abort,
      "the timer to be set with nobody answering",
    )
    assert.equal(replyText(turn), "Allowed. Your timer is set.")
    const { items } = await client.workflows.list({})
    assert.equal(items.length, 1, "OWNCALL-001: one timer waits")
    await claude.queueTurn({
      steps: [
        asks({ text: "And again", inMinutes: 5 }),
        { do: "text", chunks: ["That was it."] },
        { do: "end" },
      ],
    })

    const waiting = await waitFor(
      async () =>
        (await client.sessions.get({ sessionId: conversationId })).permissions?.[0],
      (found) => found !== undefined,
      abort,
      "the turn the timer started to ask before it sets another",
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
    const ended = await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      ({ messages }) => messages.length === 3 && messages[2]?.status === "completed",
      abort,
      "the turn the timer started to end",
    )
    assert.match(JSON.stringify(ended.messages[2]), /Time is up.*Denied\. /)
    await waitFor(
      () => client.workflows.list({}),
      ({ items: left }) => left.length === 0,
      abort,
      "no timer to be left",
    )
  },
)
