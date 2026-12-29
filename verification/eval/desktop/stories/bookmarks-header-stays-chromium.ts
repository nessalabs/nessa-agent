import { gateway, mock, story } from "../../src/index.ts"
import { headerStays } from "../bookmarks-page.ts"

export default story(
  {
    rule: "BOOKMARKPAGE-008",
    scenario: "header-stays-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => headerStays("chromium", context),
)
