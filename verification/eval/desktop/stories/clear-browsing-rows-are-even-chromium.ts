import { gateway, mock, story } from "../../src/index.ts"
import { clearRowsAreEven } from "../clear-rows-measures.ts"

export default story(
  {
    rule: "BROWSER-041",
    scenario: "clear-browsing-rows-are-even-chromium",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => clearRowsAreEven("chromium", context),
)
