import { gateway, story } from "../../src/index.ts"
import { removingInWindow } from "../account-key.ts"

export default story(
  {
    rule: "ACCOUNTKEY-016",
    scenario: "removed-in-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => removingInWindow("webkit", context),
)
