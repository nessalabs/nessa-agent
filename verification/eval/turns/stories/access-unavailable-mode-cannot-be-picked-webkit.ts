import { gateway, mock, story } from "../../src/index.ts"
import { unavailableModesStayUnpicked } from "../unavailable-modes.ts"

export default story(
  {
    rule: "ACCESS-002",
    scenario: "unavailable-mode-cannot-be-picked-webkit",
    needs: ["world.local", "agent.mock", "agent.mock.opencode", "world.window.webkit"],
    world: { gateway: gateway.local(), agents: { opencode: mock.opencode() } },
  },
  (context) => unavailableModesStayUnpicked("webkit", context),
)
