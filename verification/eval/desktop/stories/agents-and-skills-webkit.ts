import { gateway, story } from "../../src/index.ts"
import { agentsAndSkills } from "../agents-and-skills.ts"

export default story(
  {
    rule: "DEFSPAGE-011",
    scenario: "the-same-in-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => agentsAndSkills("webkit", context),
)
