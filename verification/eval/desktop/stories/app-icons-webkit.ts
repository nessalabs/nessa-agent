import { gateway, mock, story } from "../../src/index.ts"
import { appIconsInTheWindow } from "../drawn-icons.ts"

export default story(
  {
    rule: "DRAWNICON-005",
    scenario: "app-icons-in-the-window-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => appIconsInTheWindow("webkit", context),
)
