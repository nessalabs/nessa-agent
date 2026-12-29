import { gateway, story } from "../../src/index.ts"
import { pullRequestCode } from "../pull-request-code.ts"

export default story(
  {
    rule: "GHPAGE-003",
    scenario: "a-large-pull-request-read-in-the-app-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => pullRequestCode("webkit", context),
)
