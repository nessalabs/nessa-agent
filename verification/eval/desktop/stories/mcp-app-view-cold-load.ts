import { gateway, mock, story } from "../../src/index.ts"
import { appViewColdLoad } from "../cold-load.ts"

export default story(
  {
    rule: "MCPHOST-002",
    scenario: "mcp-app-view-cold-load",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => appViewColdLoad("chromium", context),
)
