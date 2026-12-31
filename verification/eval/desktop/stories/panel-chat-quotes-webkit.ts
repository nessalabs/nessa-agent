import { commentsOnSelectedWords } from "../panel-quotes.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "QUOTE-005",
    scenario: "panel-quote-comment-edit-send-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => commentsOnSelectedWords(context, "webkit"),
)
