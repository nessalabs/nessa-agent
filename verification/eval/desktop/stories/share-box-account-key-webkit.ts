import { gateway, story } from "../../src/index.ts"
import { askForTheKey } from "../share-box-account-key.ts"

export default story(
  {
    rule: "PAGEUI-010",
    scenario: "private-asks-for-the-key-in-the-window-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  (context) => askForTheKey("webkit", context),
)
