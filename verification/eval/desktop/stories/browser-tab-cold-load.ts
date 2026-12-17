import { gateway, mock, story } from "../../src/index.ts"
import { browserTabColdLoad } from "../cold-load.ts"

export default story(
  {
    rule: "BROWTAB-002",
    scenario: "browser-tab-cold-load",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => browserTabColdLoad("chromium", context),
)
