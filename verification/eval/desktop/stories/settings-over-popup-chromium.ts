import { gateway, mock, story } from "../../src/index.ts"
import { settingsWorkOverPopup } from "../settings-over-popup.ts"

export default story(
  {
    rule: "SETPAGE-002",
    scenario: "settings-over-popup-chromium",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => settingsWorkOverPopup("chromium", context),
)
