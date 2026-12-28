import { gateway, mock, story } from "../../src/index.ts"
import { unlockFromTheBox } from "../share-box-unlock.ts"

export default story(
  {
    rule: "PAGEUI-011",
    scenario: "unlock-in-the-window-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock", "artifact.window"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => unlockFromTheBox("webkit", context),
)
