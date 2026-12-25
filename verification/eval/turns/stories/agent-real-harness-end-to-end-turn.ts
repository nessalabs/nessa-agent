import assert from "node:assert/strict"
import { gateway, realCli, story, waitFor } from "../../src/index.ts"
import { withScriptedModel } from "../real-claude.ts"
import { replyText } from "../turns.ts"
import { newChat, preparedMessage } from "../../src/client-steps.ts"

const PROMPT = "Reply with the single word pong and nothing else."

export default story(
  {
    rule: "AGENT-003",
    scenario: "real-harness-end-to-end-turn",
    needs: ["world.local", "agent.realCli"],
    world: {
      gateway: gateway.local(),
      agents: { claude: realCli.claude() },
    },
  },
  async ({ world, people, abort }) =>
    withScriptedModel(
      world,
      () => ({ text: "pong" }),
      async (model) => {
        const client = await people.owner.app()
        const { sessionId: conversationId } = await newChat(client, { agent: "claude" })

        const prepared = await preparedMessage(conversationId, PROMPT)
        await client.chat.send(prepared)

        const turn = await waitFor(
          async () => {
            const view = await client.sessions.get({ sessionId: conversationId })
            const match = view.messages.find((each) => each.userText === PROMPT)
            if (match?.status === "failed" || match?.status === "cancelled") {
              throw new Error(
                `real harness turn ${match.status}: ${match.error ?? "unknown error"}`,
              )
            }
            return match
          },
          (match) => match?.status === "completed",
          abort,
          "real harness turn to complete",
        )
        assert.ok(turn)
        assert.equal(turn.status, "completed")
        assert.ok(
          replyText(turn).toLowerCase().includes("pong"),
          `real harness reply must include pong, got: ${replyText(turn)}`,
        )
        assert.ok(
          model
            .seen()
            .some((request) => request.status === 200 && request.text.includes(PROMPT)),
          "the reply came from the scripted model",
        )
      },
    ),
)
