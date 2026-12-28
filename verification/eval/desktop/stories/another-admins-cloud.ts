import { gateway, story } from "../../src/index.ts"
import { anotherAdminsCloud } from "../another-admins-cloud.ts"

export default story(
  {
    rule: "COPY-025",
    scenario: "another-admins-window",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  (context) => anotherAdminsCloud("chromium", context),
)
