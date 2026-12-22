import { gateway, mock, story } from "../../src/index.ts"
import { copyFromALink } from "../steps/library-copy.ts"

export default story(
  {
    rule: "LIBACT-009",
    scenario: "copy-box-by-pointer-and-keyboard",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => copyFromALink(context, "chromium"),
)
