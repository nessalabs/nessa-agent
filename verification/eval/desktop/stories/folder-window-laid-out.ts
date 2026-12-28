import { story } from "../../src/index.ts"
import { folderWindowLaidOut, folderWindowWorld } from "../pages/folder-window.ts"

export default story(
  {
    rule: "APPPICK-007",
    scenario: "laid-out",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: folderWindowWorld(),
  },
  (context) => folderWindowLaidOut("chromium", context),
)
