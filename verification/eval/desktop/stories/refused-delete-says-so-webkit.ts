import { gateway, mock, story } from "../../src/index.ts"
import { refusedDeleteSaysSo } from "../refused-delete.ts"

export default story(
  {
    rule: "TOAST-007",
    scenario: "refused-delete-says-so-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => refusedDeleteSaysSo(context, "webkit"),
)
