import { gateway, mock, story } from "../../src/index.ts"
import { mountedAppSidebar } from "../mounted-app.ts"

export default story(
  {
    rule: "MNTAPP-003",
    scenario: "mounted-app-sidebar-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => mountedAppSidebar("chromium", context),
)
