import { gateway, mock, story } from "../../src/index.ts"
import { chatVideoInOutputs } from "../chat-video.ts"

export default story(
  {
    rule: "CHATVIDEO-005",
    scenario: "outputs-lists-and-plays-a-video-in-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => chatVideoInOutputs("webkit", context),
)
