import { keepAPage } from "../kept-page.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "CHATVIEW-028",
    scenario: "keep-a-page-in-the-panel",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  (context) => keepAPage(context, "chromium", "ControlOrMeta+w"),
)
