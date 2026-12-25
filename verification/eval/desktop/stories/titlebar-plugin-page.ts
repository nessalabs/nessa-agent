import { gateway, story } from "../../src/index.ts"
import { pluginPageActs } from "../titlebar-plugin.ts"

export default story(
  {
    rule: "TITLEBAR-003",
    scenario: "plugin-page-moves-and-zooms",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) => pluginPageActs("chromium", context),
)
