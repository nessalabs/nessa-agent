import { gateway, mock, story } from "../../src/index.ts"
import { pageTopColor } from "../browser-page-tint.ts"

export default story(
  {
    rule: "BROWSERTINT-004",
    scenario: "browser-page-top-color-read-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => pageTopColor("webkit", context),
)
