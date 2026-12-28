import { gateway, mock, story } from "../../src/index.ts"
import { pagesKept } from "../browser-pages-kept.ts"

export default story(
  {
    rule: "BROWTAB-003",
    scenario: "browser-pages-kept-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => pagesKept("chromium", context),
)
