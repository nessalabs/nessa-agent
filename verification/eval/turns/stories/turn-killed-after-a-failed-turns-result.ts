import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { ENDING, RESULT_SAVED, sendThenKill, timesAsked } from "../saves.ts"
import { replyText } from "../turns.ts"

const PROMPT = "Fail just before the gateway dies."

export default story(
  {
    rule: "TURN-020",
    scenario: "killed-after-a-failed-turns-result",
    needs: ["world.local", "agent.mock", "fault.kill"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (context) => {
    const codex = context.world.agent("codex")
    const turn = await sendThenKill(
      context,
      PROMPT,
      [{ do: "fail", message: "Provider connection lost" }],
      (saved) => saved.includes(RESULT_SAVED) && !ENDING.test(saved),
      async (_conversationId, words) => {
        await waitFor(
          async () => timesAsked(await codex.frames(), words),
          (asked) => asked === 1,
          context.abort,
          "the agent to get the prompt",
        )
        await codex.queueTurn({
          steps: [{ do: "text", chunks: ["Went on."] }, { do: "end" }],
        })
      },
    )
    assert.equal(turn.status, "completed")
    assert.equal(turn.retried, true)
    assert.equal(replyText(turn), "Went on.")
    assert.equal(timesAsked(await codex.frames(), turn.userText), 2)
  },
)
