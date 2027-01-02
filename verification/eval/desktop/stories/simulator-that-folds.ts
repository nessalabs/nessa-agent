import { gateway, mock, story } from "../../src/index.ts"
import { personFolds } from "../folding-phone.ts"

export default story(
  {
    rule: "SIMVIEW-017",
    scenario: "person-folds-the-phone",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => personFolds("chromium", context),
)
