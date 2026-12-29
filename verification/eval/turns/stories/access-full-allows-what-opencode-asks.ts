import { gateway, mock, story } from "../../src/index.ts"
import { fullAllowsWhatTheAgentAsks } from "../full-access.ts"

export default story(
  {
    rule: "ACCESS-007",
    scenario: "full-allows-what-opencode-asks",
    needs: ["world.local", "agent.mock", "agent.mock.opencode", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { opencode: mock.opencode() } },
  },
  (context) => fullAllowsWhatTheAgentAsks("opencode", context),
)
