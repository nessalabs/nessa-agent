import { gateway, mock, story } from "../../src/index.ts"
import { outlineFilledIn } from "../document-outline-filled-in.ts"

export default story(
  {
    rule: "OUTLINE-002",
    scenario: "filled-in-while-open-in-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => outlineFilledIn("webkit", context),
)
