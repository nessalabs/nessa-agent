import { gateway, mock, story } from "../../src/index.ts"
import { stackedIconsAreSolid } from "../stacked-icons.ts"

export default story(
  {
    rule: "PROJ-022",
    scenario: "stacked-icons-are-solid-chromium",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => stackedIconsAreSolid("chromium", context),
)
