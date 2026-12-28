import { gateway, mock, story } from "../../src/index.ts"
import { liveDocOffline } from "../live-doc-offline.ts"

export default story(
  {
    rule: "DOCAWAY-001",
    scenario: "the-same-in-webkit",
    needs: [
      "world.local",
      "world.window.webkit",
      "world.window.host",
      "agent.mock",
      "artifacts.listVersions",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => liveDocOffline("webkit", context),
)
