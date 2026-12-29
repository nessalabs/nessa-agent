import { gateway, story } from "../../src/index.ts"
import { allowLastPhoneInWindow } from "../allow-last-phone.ts"

export default story(
  {
    rule: "NINTRO-011",
    scenario: "an-unsaved-choice-stays-said-in-the-window-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => allowLastPhoneInWindow("webkit", context),
)
