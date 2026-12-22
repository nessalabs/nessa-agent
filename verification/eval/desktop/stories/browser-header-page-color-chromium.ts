import { gateway, mock, story } from "../../src/index.ts"
import { headerTakesPageColor } from "../browser-page-tint.ts"

export default story(
  {
    rule: "BROWSERTINT-003",
    scenario: "browser-header-takes-page-color-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => headerTakesPageColor("chromium", context),
)
