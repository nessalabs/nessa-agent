import { gateway, story } from "../../src/index.ts"
import { actionsSitBesideTheTitle } from "../settings-header-actions.ts"

export default story(
  {
    rule: "GROUP-011",
    scenario: "actions-sit-beside-the-title-chromium",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => actionsSitBesideTheTitle("chromium", context),
)
