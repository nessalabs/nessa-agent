import { gateway, story } from "../../src/index.ts"
import { pullRequestLineNumbers } from "../pull-request-code.ts"

export default story(
  {
    rule: "GHPAGE-005",
    scenario: "six-digit-line-numbers-stay-in-their-column",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => pullRequestLineNumbers("chromium", context),
)
