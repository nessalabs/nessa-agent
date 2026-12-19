import { enterprise, enterpriseOf, story } from "../../src/index.ts"

export const placeholder =
  "ENT-2d fills the assertions: with the authority paused and the held view past its maximum age, own members keep working and cross-organization work is refused with enterprise_view_too_old, then a fresh view restores it"

export default story(
  {
    rule: "ENTORG-010",
    scenario: "authority-down",
    needs: ["world.local", "enterprise.authority", "enterprise.link"],
    world: { gateway: enterprise({ secondOrg: true }) },
  },
  async ({ world }) => {
    const harness = enterpriseOf(world)
    try {
      await harness.issueStaleViews()
      await harness.authorityDown()
      throw new Error(placeholder)
    } finally {
      await harness.calm()
    }
  },
)
