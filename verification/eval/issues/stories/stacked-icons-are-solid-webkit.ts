import { gateway, mock, story } from "../../src/index.ts"
import { stackedIconsAreSolid } from "../stacked-icons.ts"

export default story(
  {
    rule: "PROJ-022",
    scenario: "stacked-icons-are-solid-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => stackedIconsAreSolid("webkit", context),
)
