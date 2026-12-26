import { gateway, story } from "../../src/index.ts"
import { githubAppIsOneRow } from "../webhooks-github-app.ts"

export default story(
  {
    rule: "NCHOOK-003",
    scenario: "the-github-app-is-one-row-in-a-browser",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => githubAppIsOneRow("chromium", context),
)
