import { pageShowsAndCannotAct } from "../agent-page.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "CHATVIEW-021",
    scenario: "page-shows-and-cannot-act-webkit",
    needs: ["world.local", "agent.mock", "world.window.webkit", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  (context) => pageShowsAndCannotAct(context, "webkit"),
)
