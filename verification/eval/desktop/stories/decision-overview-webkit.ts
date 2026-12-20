import { gateway, mock, story } from "../../src/index.ts"
import { runDecisionOverviewStory } from "../decision-overview.ts"

export default story(
  {
    rule: "DOVR-006",
    scenario: "overview-a11y-chromium-webkit",
    needs: ["world.local", "agent.mock", "world.window.webkit", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => runDecisionOverviewStory("webkit", context),
)
