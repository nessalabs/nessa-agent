import { gateway, story } from "../../src/index.ts"
import { removingInWindow } from "../account-key.ts"

export default story(
  {
    rule: "ACCOUNTKEY-016",
    scenario: "removed-in-the-window",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => removingInWindow("chromium", context),
)
