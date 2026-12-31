import { pullChecksInACard } from "../pull-checks-card.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "CHATVIEW-036",
    scenario: "pull-checks-in-a-card",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  (context) => pullChecksInACard(context, "chromium"),
)
