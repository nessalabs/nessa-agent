import { gateway, mock, story } from "../../src/index.ts"
import { libraryBarKeepsRight } from "../library-bar-measures.ts"

export default story(
  {
    rule: "LIBTAB-013",
    scenario: "library-bar-keeps-right-chromium",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => libraryBarKeepsRight("chromium", context),
)
