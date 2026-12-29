import { gateway, story } from "../../src/index.ts"
import { pullRequestCode } from "../pull-request-code.ts"

export default story(
  {
    rule: "GHPAGE-003",
    scenario: "a-large-pull-request-read-in-the-app",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => pullRequestCode("chromium", context),
)
