import { gateway, mock, story } from "../../src/index.ts"
import { smallestWindowHolds } from "../small-window.ts"

export default story(
  {
    rule: "RESP-003",
    scenario: "smallest-window-holds-chromium",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => smallestWindowHolds("chromium", context),
)
