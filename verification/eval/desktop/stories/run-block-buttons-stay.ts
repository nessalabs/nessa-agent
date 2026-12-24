import { gateway, mock, story } from "../../src/index.ts"
import { runBlockButtonsStay } from "../pages/run-blocks.ts"

export default story(
  {
    rule: "RUNBLK-002",
    scenario: "open-beside-stays-under-the-pointer-as-a-run-ends",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => runBlockButtonsStay("chromium", context),
)
