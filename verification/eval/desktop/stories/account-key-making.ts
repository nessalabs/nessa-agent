import { gateway, story } from "../../src/index.ts"
import { makingKeyInWindow } from "../account-key.ts"

export default story(
  {
    rule: "ACCOUNTKEY-013",
    scenario: "sync-in-the-window",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => makingKeyInWindow("chromium", context),
)
