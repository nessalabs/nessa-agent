import { gateway, mock, story } from "../../src/index.ts"
import { scrollBarLeavesWithTheCard } from "../chat-details-scroll-bar.ts"

export default story(
  {
    rule: "CHATDET-002",
    scenario: "chat-scroll-bar-leaves-with-the-card-in-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => scrollBarLeavesWithTheCard("webkit", context),
)
