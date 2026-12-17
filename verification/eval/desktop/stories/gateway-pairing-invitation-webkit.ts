import { gateway, mock, story } from "../../src/index.ts"
import { invitationLifecycle } from "../gateway-pairing.ts"

export default story(
  {
    rule: "GWPAIR-001",
    scenario: "gateway-pairing-invitation-lifecycle-and-resume-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: {
      gateway: gateway.local({ native: true }),
      agents: { codex: mock.codex() },
    },
  },
  (context) => invitationLifecycle("webkit", context),
)
