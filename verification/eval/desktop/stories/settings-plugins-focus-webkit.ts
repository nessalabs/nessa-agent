import { gateway, story } from "../../src/index.ts"
import { pluginsFocusInWindow } from "../plugins-focus.ts"

export default story(
  {
    rule: "PLUGIN-017",
    scenario: "focus-follows-the-page-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => pluginsFocusInWindow("webkit", context),
)
