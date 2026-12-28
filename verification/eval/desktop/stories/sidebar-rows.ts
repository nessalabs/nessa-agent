import { gateway, story } from "../../src/index.ts"
import { rowsShowNoBullets } from "../sidebar-rows.ts"

export default story(
  {
    rule: "SHAREDCTL-002",
    scenario: "sidebar-rows-show-no-bullets",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) => rowsShowNoBullets("chromium", context),
)
