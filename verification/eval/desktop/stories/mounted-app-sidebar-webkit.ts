import { gateway, mock, story } from "../../src/index.ts"
import { mountedAppSidebar } from "../mounted-app.ts"

export default story(
  {
    rule: "MNTAPP-003",
    scenario: "mounted-app-sidebar-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => mountedAppSidebar("webkit", context),
)
