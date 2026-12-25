import { gateway, mock, story } from "../../src/index.ts"
import { everyPageActs } from "../titlebar-pages.ts"

export default story(
  {
    rule: "TITLEBAR-001",
    scenario: "every-page-moves-and-zooms",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => everyPageActs("chromium", context),
)
