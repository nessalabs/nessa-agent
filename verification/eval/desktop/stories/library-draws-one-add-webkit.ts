import { gateway, mock, story } from "../../src/index.ts"
import { libraryDrawsOneAdd } from "../library-one-add.ts"

export default story(
  {
    rule: "LIBTAB-014",
    scenario: "library-draws-one-add-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => libraryDrawsOneAdd("webkit", context),
)
