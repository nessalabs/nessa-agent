import { gateway, mock, story } from "../../src/index.ts"
import { scrollBarLeavesWithTheCard } from "../chat-details-scroll-bar.ts"

export default story(
  {
    rule: "CHATDET-002",
    scenario: "chat-scroll-bar-leaves-with-the-card",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => scrollBarLeavesWithTheCard("chromium", context),
)
