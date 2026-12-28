import { gateway, mock, story } from "../../src/index.ts"
import { pageRowCard } from "../browser-bookmark.ts"

export default story(
  {
    rule: "BROWSERMARK-006",
    scenario: "browser-page-row-card-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => pageRowCard("chromium", context),
)
