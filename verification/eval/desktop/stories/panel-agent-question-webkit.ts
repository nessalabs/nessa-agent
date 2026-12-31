import { answersQuestionsOnTheMessageBox } from "../panel-questions.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "PANELASK-015",
    scenario: "panel-answers-questions-on-the-message-box-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  (context) => answersQuestionsOnTheMessageBox(context, "webkit"),
)
