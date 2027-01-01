import { gateway, story } from "../../src/index.ts"
import { agentsAndSkills } from "../agents-and-skills.ts"

export default story(
  {
    rule: "DEFSPAGE-011",
    scenario: "found-changed-and-written",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => agentsAndSkills("chromium", context),
)
