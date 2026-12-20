import { gateway, mock, story } from "../../src/index.ts"
import { runDecisionOverviewStory } from "../decision-overview.ts"

export default story(
  {
    rule: "DOVR-004",
    scenario: "overview-shows-counts-and-reason",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => runDecisionOverviewStory("chromium", context),
)
