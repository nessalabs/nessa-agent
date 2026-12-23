import { gateway, mock, story } from "../../src/index.ts"
import { drawnIconsInTheWindow } from "../drawn-icons.ts"

export default story(
  {
    rule: "DRAWNICON-004",
    scenario: "drawn-icons-in-the-window",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifact.library",
    ],
    world: {
      gateway: gateway.local(),
      agents: {
        codex: mock.codex(),
        claude: mock.claude(),
        opencode: mock.opencode(),
        kiro: mock.kiro(),
      },
    },
  },
  (context) => drawnIconsInTheWindow("chromium", context),
)
