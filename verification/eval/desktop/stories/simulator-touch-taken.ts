import { gateway, mock, story } from "../../src/index.ts"
import { touchComesBack } from "../touch-taken.ts"

export default story(
  {
    rule: "SIMVIEW-025",
    scenario: "touch-comes-back",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => touchComesBack("chromium", context),
)
