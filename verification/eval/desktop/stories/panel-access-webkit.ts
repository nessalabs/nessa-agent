import { allowsAccessBeforeChatting } from "../panel-access.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "PANELACCESS-004",
    scenario: "panel-allows-access-before-chatting-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => allowsAccessBeforeChatting(context, "webkit"),
)
