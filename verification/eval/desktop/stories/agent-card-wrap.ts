import { gateway, mock, story } from "../../src/index.ts"
import { closeTakesItAway, refusedClaudeSetup } from "../pages/agent-setup.ts"
import { assertBeside, assertUnder, narrow, readWrap } from "../pages/wrap.ts"

const TITLE = ".agent-mark-card-text > h3"
const ACTIONS = ".agent-mark-card-actions"

export default story(
  {
    rule: "AGENTMISS-002",
    scenario: "card-actions-wrap-full-width",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "world.window.chromium",
      "world.window.webkit",

      "world.window.host",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async (context) => {
    for (const engine of ["chromium", "webkit"] as const) {
      const setup = await refusedClaudeSetup(
        context,
        "needs-authentication",
        "Claude isn’t signed in",
        false,
        engine,
      )
      try {
        const wide = await readWrap(setup.card, TITLE, ACTIONS)
        assertBeside(wide, `${engine} wide card`)
        await narrow(setup.card, 260)
        assertUnder(await readWrap(setup.card, TITLE, ACTIONS), `${engine} 260px card`)
        await closeTakesItAway(setup, context.abort)
      } finally {
        await setup.window.close()
      }
    }
  },
)
