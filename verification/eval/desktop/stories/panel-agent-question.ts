import { answersQuestionsOnTheMessageBox } from "../panel-questions.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "PANELASK-015",
    scenario: "panel-answers-questions-on-the-message-box",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  (context) => answersQuestionsOnTheMessageBox(context, "chromium"),
)
