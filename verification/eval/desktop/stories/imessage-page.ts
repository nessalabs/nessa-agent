import { story } from "../../src/index.ts"
import { appWorld } from "../apps.ts"
import { imessagePageActs } from "../imessage-page.ts"

export default story(
  {
    rule: "MESSAGES-020",
    scenario: "laid-out-like-messages",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  (context) => imessagePageActs("chromium", context),
)
