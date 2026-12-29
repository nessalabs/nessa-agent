import { gateway, story } from "../../src/index.ts"
import { pullRequestGuide } from "../pull-request-code.ts"

export default story(
  {
    rule: "GHPAGE-010",
    scenario: "a-guide-asked-for-in-the-app-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => pullRequestGuide("webkit", context),
)
