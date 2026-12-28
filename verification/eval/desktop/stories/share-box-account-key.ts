import { gateway, story } from "../../src/index.ts"
import { askForTheKey } from "../share-box-account-key.ts"

export default story(
  {
    rule: "PAGEUI-010",
    scenario: "private-asks-for-the-key-in-the-window",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) => askForTheKey("chromium", context),
)
