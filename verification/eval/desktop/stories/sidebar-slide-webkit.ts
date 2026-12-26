import { gateway, mock, story } from "../../src/index.ts"
import { sidebarAndPageSlideAsOne } from "../sidebar-slide.ts"

export default story(
  {
    rule: "COLUMNS-002",
    scenario: "sidebar-and-page-slide-as-one-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => sidebarAndPageSlideAsOne("webkit", context),
)
