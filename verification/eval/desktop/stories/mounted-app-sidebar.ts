import { story } from "../../src/index.ts"
import { appWorld } from "../apps.ts"
import { mountedAppSidebar } from "../mounted-app.ts"

export default story(
  {
    rule: "MNTAPP-003",
    scenario: "mounted-app-sidebar-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  (context) => mountedAppSidebar("chromium", context),
)
