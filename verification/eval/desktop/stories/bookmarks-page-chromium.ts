import { gateway, mock, story } from "../../src/index.ts"
import { bookmarksPage } from "../bookmarks-page.ts"

export default story(
  {
    rule: "BOOKMARKPAGE-007",
    scenario: "bookmarks-page-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => bookmarksPage("chromium", context),
)
