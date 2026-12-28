import { gateway, story } from "../../src/index.ts"
import { approvalAboveAnArtifact } from "../account-key-above.ts"

export default story(
  {
    rule: "ACCOUNTKEY-005",
    scenario: "above-an-artifact-in-the-window",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => approvalAboveAnArtifact("chromium", context),
)
