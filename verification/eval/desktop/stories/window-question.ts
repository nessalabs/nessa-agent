import { answersOnTheMessageBox } from "../window-question.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "WINASK-005",
    scenario: "window-answers-on-the-message-box",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => answersOnTheMessageBox(context, "chromium"),
)
