import { gateway, mock, story } from "../../src/index.ts"
import { savedAndOpened } from "../browser-bookmark.ts"

export default story(
  {
    rule: "BROWSERMARK-004",
    scenario: "browser-bookmark-saved-and-opened-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => savedAndOpened("webkit", context),
)
