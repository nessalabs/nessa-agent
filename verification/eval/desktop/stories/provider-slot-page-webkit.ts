import { gateway, story } from "../../src/index.ts"
import { providerSlotInWindow } from "../provider-slot.ts"

export default story(
  {
    rule: "PROVIDER-027",
    scenario: "slot-page-sandboxed-and-closed-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => providerSlotInWindow("webkit", context),
)
