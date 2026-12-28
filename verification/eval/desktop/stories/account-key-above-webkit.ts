import { gateway, story } from "../../src/index.ts"
import { approvalAboveAnArtifact } from "../account-key-above.ts"

export default story(
  {
    rule: "ACCOUNTKEY-005",
    scenario: "above-an-artifact-in-the-window-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => approvalAboveAnArtifact("webkit", context),
)
