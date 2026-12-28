import { gateway, mock, story } from "../../src/index.ts"
import { addressFieldIsOneSurface } from "../browser-address-field.ts"

export default story(
  {
    rule: "BROWSERTAB-005",
    scenario: "browser-address-field-one-surface-chromium",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => addressFieldIsOneSurface("chromium", context),
)
