import { repliesToSelectedWords } from "../panel-quotes.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "QUOTE-005",
    scenario: "panel-reply-to-words",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => repliesToSelectedWords(context, "chromium"),
)
