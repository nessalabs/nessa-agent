import { gateway, mock, story } from "../../src/index.ts"
import { liveDocDeletedMeanwhile } from "../live-doc-killed.ts"

export default story(
  {
    rule: "DOCWIRE-010",
    scenario: "deleted-while-the-app-was-closed",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifacts.listVersions",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => liveDocDeletedMeanwhile("chromium", context),
)
