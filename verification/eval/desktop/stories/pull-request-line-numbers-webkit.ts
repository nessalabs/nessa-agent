import { gateway, story } from "../../src/index.ts"
import { pullRequestLineNumbers } from "../pull-request-code.ts"

export default story(
  {
    rule: "GHPAGE-005",
    scenario: "six-digit-line-numbers-stay-in-their-column-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => pullRequestLineNumbers("webkit", context),
)
