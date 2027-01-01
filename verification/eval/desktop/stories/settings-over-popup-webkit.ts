import { gateway, mock, story } from "../../src/index.ts"
import { settingsWorkOverPopup } from "../settings-over-popup.ts"

export default story(
  {
    rule: "SETPAGE-002",
    scenario: "settings-over-popup-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => settingsWorkOverPopup("webkit", context),
)
