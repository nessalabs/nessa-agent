import { gateway, story } from "../../src/index.ts"
import { planUsageInWindow } from "../plan-usage.ts"

export default story(
  {
    rule: "CLOUDPLAN-006",
    scenario: "preview-window-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => planUsageInWindow("webkit", context),
)
