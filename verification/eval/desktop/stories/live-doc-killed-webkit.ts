import { gateway, mock, story } from "../../src/index.ts"
import { liveDocKilled } from "../live-doc-killed.ts"

export default story(
  {
    rule: "DOCWIRE-009",
    scenario: "killed-and-started-again-in-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock", "artifacts.listVersions"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => liveDocKilled("webkit", context),
)
