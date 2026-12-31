import { allowsAccessBeforeChatting } from "../panel-access.ts"
import { gateway, story } from "../../src/index.ts"

export default story(
  {
    rule: "PANELACCESS-004",
    scenario: "panel-allows-access-before-chatting-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) => allowsAccessBeforeChatting(context, "webkit"),
)
