import { gateway, mock, story } from "../../src/index.ts"
import { touchGoesOn } from "../touch-taken.ts"

export default story(
  {
    rule: "SIMVIEW-025",
    scenario: "touch-goes-on",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => touchGoesOn("chromium", context),
)
