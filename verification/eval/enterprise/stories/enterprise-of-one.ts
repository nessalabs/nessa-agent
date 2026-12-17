import { gateway, story } from "../../src/index.ts"

export const placeholder =
  "E2 fills this: a fresh local gateway answers enterprise.status as an enterprise of one, and its people, shares and settings are as before"

export default story(
  {
    rule: "ENTORG-009",
    scenario: "status-of-one",
    needs: ["world.local", "enterprise.link"],
    world: { gateway: gateway.local() },
  },
  async () => {
    throw new Error(placeholder)
  },
)
