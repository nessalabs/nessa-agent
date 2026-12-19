import { gateway, story } from "../../src/index.ts"
import { mountedAppSidebar } from "../mounted-app.ts"

export default story(
  {
    rule: "MNTAPP-003",
    scenario: "mounted-app-sidebar-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) => mountedAppSidebar("chromium", context),
)
