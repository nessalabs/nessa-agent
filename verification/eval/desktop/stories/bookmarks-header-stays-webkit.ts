import { gateway, mock, story } from "../../src/index.ts"
import { headerStays } from "../bookmarks-page.ts"

export default story(
  {
    rule: "BOOKMARKPAGE-008",
    scenario: "header-stays-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => headerStays("webkit", context),
)
