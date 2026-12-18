import { gateway, story } from "../../src/index.ts"
import { mountedAppSidebar } from "../mounted-app.ts"

export default story(
  {
    rule: "MNTAPP-003",
    scenario: "mounted-app-sidebar-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) => mountedAppSidebar("webkit", context),
)
