import { gateway, mock, story } from "../../src/index.ts"
import { picksAModelInThePanel } from "../panel-model.ts"

export default story(
  {
    rule: "CHATCORE-005",
    scenario: "panel-picks-a-model",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => picksAModelInThePanel(context, "chromium"),
)
