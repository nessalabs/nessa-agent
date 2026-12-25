import { gateway, mock, story } from "../../src/index.ts"
import { oneNoticeInPageColor } from "../browser-notice.ts"

export default story(
  {
    rule: "BROWSERNOTICE-002",
    scenario: "browser-one-notice-in-page-color-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => oneNoticeInPageColor("webkit", context),
)
