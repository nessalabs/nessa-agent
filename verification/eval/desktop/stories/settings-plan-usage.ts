import { gateway, story } from "../../src/index.ts"
import { planUsageInWindow } from "../plan-usage.ts"

export default story(
  {
    rule: "CLOUDPLAN-006",
    scenario: "preview-window",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => planUsageInWindow("chromium", context),
)
