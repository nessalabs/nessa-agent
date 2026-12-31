import { story } from "../../src/index.ts"
import { appWorld } from "../apps.ts"
import { imessagePageActs } from "../imessage-page.ts"

export default story(
  {
    rule: "MESSAGES-020",
    scenario: "laid-out-like-messages-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  (context) => imessagePageActs("webkit", context),
)
