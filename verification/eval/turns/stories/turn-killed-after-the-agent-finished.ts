import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { AGENT_FINISHED, RESULT_SAVED, sendThenKill, timesAsked } from "../saves.ts"
import { replyText } from "../turns.ts"

const PROMPT = "Finish just before the gateway dies."

export default story(
  {
    rule: "TURN-020",
    scenario: "killed-after-the-agent-finished",
    needs: ["world.local", "agent.mock", "fault.kill"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (context) => {
    const turn = await sendThenKill(
      context,
      PROMPT,
      [{ do: "text", chunks: ["Done once."] }, { do: "end" }],
      (saved) => saved.includes(AGENT_FINISHED) && !saved.includes(RESULT_SAVED),
    )
    assert.equal(turn.status, "completed")
    assert.equal(turn.retried, undefined)
    assert.equal(replyText(turn), "Done once.")
    assert.equal(
      timesAsked(await context.world.agent("codex").frames(), turn.userText),
      1,
    )
  },
)
