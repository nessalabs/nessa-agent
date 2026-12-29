import { gateway, mock, story } from "../../src/index.ts"
import { textBoxesHaveNoHandle } from "../text-boxes.ts"

export default story(
  {
    rule: "TEXTBOX-001",
    scenario: "text-boxes-have-no-handle-in-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => textBoxesHaveNoHandle("webkit", context),
)
