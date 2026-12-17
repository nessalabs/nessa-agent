import { enterprise, enterpriseOf, story } from "../../src/index.ts"

export const placeholder =
  "E1 and E2 fill the assertions: the two organization gateways join the served authority through the product methods and see each other in their views"

export default story(
  {
    rule: "ENTORG-008",
    scenario: "join-two-orgs",
    needs: ["world.local", "enterprise.authority", "enterprise.link"],
    world: { gateway: enterprise({ joined: false, secondOrg: true }) },
  },
  async ({ world }) => {
    const harness = enterpriseOf(world)
    try {
      throw new Error(placeholder)
    } finally {
      await harness.calm()
    }
  },
)
