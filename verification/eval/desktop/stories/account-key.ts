import { gateway, story } from "../../src/index.ts"
import { accountKeyInWindow } from "../account-key.ts"

export default story(
  {
    rule: "ACCOUNTKEY-007",
    scenario: "approve-in-the-window",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => accountKeyInWindow("chromium", context),
)
