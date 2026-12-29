import { gateway, mock, story } from "../../src/index.ts"
import { fullAllowsWhatTheAgentAsks } from "../full-access.ts"

export default story(
  {
    rule: "ACCESS-007",
    scenario: "full-allows-what-the-agent-asks",
    needs: ["world.local", "agent.mock", "agent.mock.kiro", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  (context) => fullAllowsWhatTheAgentAsks("kiro", context),
)
