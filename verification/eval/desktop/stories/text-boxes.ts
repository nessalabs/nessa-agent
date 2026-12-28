import { gateway, mock, story } from "../../src/index.ts"
import { textBoxesHaveNoHandle } from "../text-boxes.ts"

export default story(
  {
    rule: "TEXTBOX-001",
    scenario: "text-boxes-have-no-handle",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => textBoxesHaveNoHandle("chromium", context),
)
