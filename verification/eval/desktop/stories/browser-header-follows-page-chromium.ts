import { gateway, mock, story } from "../../src/index.ts"
import { headerFollowsPage } from "../browser-page-tint.ts"

export default story(
  {
    rule: "BROWSERTINT-006",
    scenario: "browser-header-follows-page-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => headerFollowsPage("chromium", context),
)
