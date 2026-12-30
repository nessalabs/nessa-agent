import { gateway, mock, story } from "../../src/index.ts"
import { chatVideoPlays } from "../chat-video.ts"

export default story(
  {
    rule: "CHATVIDEO-002",
    scenario: "published-video-plays-in-the-chat-in-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => chatVideoPlays("webkit", context),
)
