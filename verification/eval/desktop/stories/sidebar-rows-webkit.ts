import { gateway, story } from "../../src/index.ts"
import { rowsShowNoBullets } from "../sidebar-rows.ts"

export default story(
  {
    rule: "SHAREDCTL-002",
    scenario: "sidebar-rows-show-no-bullets-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) => rowsShowNoBullets("webkit", context),
)
