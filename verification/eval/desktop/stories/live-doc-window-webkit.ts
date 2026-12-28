import { gateway, mock, story } from "../../src/index.ts"
import { liveDocWindow } from "../live-doc-window.ts"

export default story(
  {
    rule: "LIVEUI-002",
    scenario: "the-same-in-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => liveDocWindow("webkit", context),
)
