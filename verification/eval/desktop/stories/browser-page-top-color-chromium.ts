import { gateway, mock, story } from "../../src/index.ts"
import { pageTopColor } from "../browser-page-tint.ts"

export default story(
  {
    rule: "BROWSERTINT-004",
    scenario: "browser-page-top-color-read-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => pageTopColor("chromium", context),
)
