import { story } from "../../src/index.ts"
import { tabAndRowMatch } from "../tab-measures.ts"
import { WITH_WINDOW } from "../window/issues-view.ts"
import { agentWorld } from "../world.ts"

export default story(
  {
    rule: "PROJ-021",
    scenario: "tab-and-recents-row-share-their-measures",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  (context) => tabAndRowMatch("chromium", context),
)
