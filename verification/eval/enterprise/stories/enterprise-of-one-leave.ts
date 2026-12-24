import assert from "node:assert/strict"
import { gateway, person, story } from "../../src/index.ts"

export default story(
  {
    rule: "ENTORG-019",
    scenario: "of-one-cannot-leave",
    needs: ["world.local", "enterprise.status"],
    world: {
      gateway: gateway.local({ native: true }),
      people: { owner: person({ role: "owner" }), ada: person() },
    },
  },
  async ({ people }) => {
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    await assert.rejects(
      ada.calls.organization.leaveEnterprise(),
      (error: unknown) => /forbidden/.test(String(error)),
      "only an organization admin asks to leave",
    )
    await assert.rejects(
      owner.calls.organization.leaveEnterprise(),
      (error: unknown) => /enterprise_of_one/.test(String(error)),
      "an enterprise of one cannot be left",
    )
    const status = await owner.calls.organization.getEnterprise()
    assert.equal(status.ofOne, true)
    assert.equal(status.organizations[0]?.state, "joined", "nothing changed")
  },
)
