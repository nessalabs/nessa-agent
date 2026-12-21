import { gateway, mock, story } from "../../src/index.ts"
import { titlebarAddClearance } from "../titlebar-add-clearance.ts"

export default story(
  {
    rule: "BROWSERTAB-003",
    scenario: "stripless-browser-toolbar-clears-titlebar-add-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => titlebarAddClearance("webkit", context),
)
