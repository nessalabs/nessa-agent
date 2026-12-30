import { asksAgainAfterAMissedQuestion } from "../panel-questions.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "PANELASK-010",
    scenario: "asks-again-against-a-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => asksAgainAfterAMissedQuestion(context, "chromium"),
)
