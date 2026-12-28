import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { RESULT_SAVED, sendThenKill, timesAsked } from "../saves.ts"
import { replyText } from "../turns.ts"

const PROMPT = "Go on after the gateway dies while it shuts down."

export default story(
  {
    rule: "TURN-020",
    scenario: "killed-after-a-cut-turns-result",
    needs: ["world.local", "agent.mock", "fault.kill"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (context) => {
    const { world, people, abort } = context
    const codex = world.agent("codex")
    const turn = await sendThenKill(
      context,
      PROMPT,
      [{ do: "text", chunks: ["Working."] }, { do: "wait-cancel" }],
      (saved) => saved.includes(RESULT_SAVED),
      async (conversationId) => {
        const client = await people.owner.app()
        await waitFor(
          async () =>
            (await client.sessions.get({ sessionId: conversationId })).messages.at(-1),
          (message) => message !== undefined && replyText(message) === "Working.",
          abort,
          "the agent to work on the turn",
        )
        await codex.queueTurn({
          steps: [{ do: "text", chunks: ["Went on."] }, { do: "end" }],
        })
        void world.faults.kill("gateway", "SIGTERM")
      },
    )
    assert.equal(turn.status, "completed")
    assert.equal(turn.retried, true)
    assert.equal(replyText(turn), "Went on.")
    assert.equal(timesAsked(await codex.frames(), turn.userText), 2)
  },
)
