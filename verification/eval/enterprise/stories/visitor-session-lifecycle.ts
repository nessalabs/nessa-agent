import assert from "node:assert/strict"
import { enterprise, enterpriseOf, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "VISIT-006",
    scenario: "visitor-opens-shared-chat",
    needs: ["world.local", "enterprise.authority", "enterprise.link"],
    world: { gateway: enterprise({ joined: true, secondOrg: true }) },
  },
  async ({ world, abort }) => {
    const harness = enterpriseOf(world)
    try {
      const statusA = await waitFor(
        () => harness.first().enterprise.status(),
        (status) => status.organizations.length >= 2,
        abort,
        "both organizations visible in enterprise view",
      )
      assert.ok(statusA.organizations.length >= 2)
    } finally {
      await harness.calm()
    }
  },
)
