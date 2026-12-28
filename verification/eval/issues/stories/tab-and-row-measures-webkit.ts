import { story } from "../../src/index.ts"
import { tabAndRowMatch } from "../tab-measures.ts"
import { WITH_PROJECTS, agentWorld } from "../world.ts"

export default story(
  {
    rule: "PROJ-021",
    scenario: "tab-and-recents-row-share-their-measures-webkit",
    needs: [...WITH_PROJECTS, "world.window.webkit"],
    world: agentWorld(),
  },
  (context) => tabAndRowMatch("webkit", context),
)
