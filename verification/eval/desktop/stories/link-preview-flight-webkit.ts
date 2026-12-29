import { gateway, mock, story } from "../../src/index.ts"
import { flyBetweenLinkAndPage } from "../link-flight.ts"

export default story(
  {
    rule: "LINKPOP-008",
    scenario: "link-preview-flight-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { page } = await people.owner.window("webkit", { host: "desktop" })
    await flyBetweenLinkAndPage(page, owner, world.agent("codex"), abort)
  },
)
