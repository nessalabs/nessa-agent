import { gateway, mock, story } from "../../src/index.ts"
import { chatCardDownTheList } from "../chat-cards.ts"

export default story(
  {
    rule: "CHATCARD-003",
    scenario: "chat-card-down-the-list-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => chatCardDownTheList("webkit", context),
)
