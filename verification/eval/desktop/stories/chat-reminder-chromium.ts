import { gateway, mock, story } from "../../src/index.ts"
import { chatReminder } from "../chat-reminder.ts"

export default story(
  {
    rule: "CHATREMIND-001",
    scenario: "chat-reminder-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => chatReminder("chromium", context),
)
