import { gateway, mock, story } from "../../src/index.ts"
import { toolbarRestsQuietly } from "../titlebar-add-clearance.ts"

export default story(
  {
    rule: "BROWSERTAB-004",
    scenario: "browser-toolbar-rests-quietly-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => toolbarRestsQuietly("webkit", context),
)
