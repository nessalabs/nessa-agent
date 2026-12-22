import { gateway, story } from "../../src/index.ts"
import { replacingInWindow } from "../account-key.ts"

export default story(
  {
    rule: "ACCOUNTKEY-014",
    scenario: "replaced-in-the-window",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => replacingInWindow("chromium", context),
)
