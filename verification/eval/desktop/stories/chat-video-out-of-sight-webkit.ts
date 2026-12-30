import { gateway, mock, story } from "../../src/index.ts"
import { chatVideoOutOfSight } from "../chat-video.ts"

export default story(
  {
    rule: "CHATVIDEO-008",
    scenario: "a-started-video-goes-on-out-of-sight-in-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => chatVideoOutOfSight("webkit", context),
)
