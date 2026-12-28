import { gateway, story } from "../../src/index.ts"
import { savedLookIsIgnored } from "../fixed-look.ts"

export default story(
  {
    rule: "SCHEME-003",
    scenario: "saved-look-ignored-in-the-window-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => savedLookIsIgnored("webkit", context),
)
