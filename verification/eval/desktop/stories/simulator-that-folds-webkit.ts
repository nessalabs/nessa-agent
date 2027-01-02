import { gateway, mock, story } from "../../src/index.ts"
import { personFolds } from "../folding-phone.ts"

export default story(
  {
    rule: "SIMVIEW-017",
    scenario: "folds-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => personFolds("webkit", context),
)
