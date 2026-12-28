import { gateway, mock, story } from "../../src/index.ts"
import { pageOverDeletedChat } from "../steps/page-behind-chat.ts"

export default story(
  {
    rule: "SIDEBAR-003",
    scenario: "chat-behind-deleted-elsewhere",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => pageOverDeletedChat(context, "chromium"),
)
