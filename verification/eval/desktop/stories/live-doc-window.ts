import { gateway, mock, story } from "../../src/index.ts"
import { liveDocWindow } from "../live-doc-window.ts"

export default story(
  {
    rule: "LIVEUI-002",
    scenario: "type-with-others-read-only-away-and-closed",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => liveDocWindow("chromium", context),
)
