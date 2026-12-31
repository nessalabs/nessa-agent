import { gateway, mock, story } from "../../src/index.ts"
import { chatReminder } from "../chat-reminder.ts"

export default story(
  {
    rule: "CHATREMIND-001",
    scenario: "chat-reminder-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => chatReminder("webkit", context),
)
