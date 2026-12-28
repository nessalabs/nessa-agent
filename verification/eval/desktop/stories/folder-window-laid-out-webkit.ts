import { story } from "../../src/index.ts"
import { folderWindowLaidOut, folderWindowWorld } from "../pages/folder-window.ts"

export default story(
  {
    rule: "APPPICK-008",
    scenario: "laid-out-webkit",
    needs: ["world.local", "agent.mock", "world.window.webkit", "world.window.host"],
    world: folderWindowWorld(),
  },
  (context) => folderWindowLaidOut("webkit", context),
)
