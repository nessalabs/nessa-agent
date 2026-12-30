import { gateway, mock, story } from "../../src/index.ts"
import { largeVideoStartsAfterPlay } from "../chat-video.ts"

export default story(
  {
    rule: "CHATVIDEO-003",
    scenario: "a-large-video-starts-after-play",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => largeVideoStartsAfterPlay("chromium", context),
)
