import { gateway, story } from "../../src/index.ts"
import { anotherAdminsCloud } from "../another-admins-cloud.ts"

export default story(
  {
    rule: "COPY-025",
    scenario: "another-admins-window-in-webkit",
    needs: ["world.local", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  (context) => anotherAdminsCloud("webkit", context),
)
