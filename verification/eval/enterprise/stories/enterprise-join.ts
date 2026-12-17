import { gateway, story } from "../../src/index.ts"

export const placeholder = "E1 and E2 fill this: two organization gateways join one served authority through the product methods and see each other in their views"

export default story(
  {
    rule: "ENTORG-008",
    scenario: "join-two-orgs",
    needs: ["world.local", "enterprise.link"],
    world: { gateway: gateway.local() },
  },
  async () => {
    throw new Error(placeholder)
  },
)
