import { gateway, story } from "../../src/index.ts"
import { compactCards } from "../compact-cards.ts"

export default story(
  {
    rule: "CHATVIEW-023",
    scenario: "cards-stay-compact-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => compactCards("webkit", context),
)
