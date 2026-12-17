import { gateway, story } from "../../src/index.ts"

export const placeholder = "E2 fills this: with the authority stopped past the view's maximum age, own members keep working and cross-organization work is refused with enterprise_view_too_old"

export default story(
  {
    rule: "ENTORG-010",
    scenario: "authority-down",
    needs: ["world.local", "enterprise.link"],
    world: { gateway: gateway.local() },
  },
  async () => {
    throw new Error(placeholder)
  },
)
