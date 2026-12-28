import { gateway, mock, story } from "../../src/index.ts"
import { buildTogether } from "../building-together.ts"

export default story(
  {
    rule: "BUILDUI-002",
    scenario: "invite-a-builder-then-merge-and-publish-in-the-window-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => buildTogether("webkit", context),
)
