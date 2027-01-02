import { gateway, mock, story } from "../../src/index.ts"
import { picksAccessDuringATurn } from "../panel-tool-approval.ts"

export default story(
  {
    rule: "ACCESS-008",
    scenario: "panel-picks-access-during-a-turn-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => picksAccessDuringATurn(context, "webkit"),
)
