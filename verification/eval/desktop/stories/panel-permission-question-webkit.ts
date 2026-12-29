import { answersOneAtATimeAndTakesWords } from "../panel-questions.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "PANELASK-008",
    scenario: "panel-asks-one-at-a-time-and-takes-words-webkit",
    needs: [
      "world.local",
      "world.window.webkit",
      "world.window.host",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  (context) => answersOneAtATimeAndTakesWords(context, "webkit"),
)
