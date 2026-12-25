import { gateway, mock, story } from "../../src/index.ts"
import { everyPageActs } from "../titlebar-pages.ts"

export default story(
  {
    rule: "TITLEBAR-001",
    scenario: "every-page-moves-and-zooms-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => everyPageActs("webkit", context),
)
