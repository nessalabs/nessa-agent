import assert from "node:assert/strict"
import { gateway, person, story } from "../../src/index.ts"

export default story(
  {
    rule: "ENTORG-009",
    scenario: "status-of-one",
    needs: ["world.local", "enterprise.status"],
    world: {
      gateway: gateway.local({ native: true }),
      people: { owner: person({ role: "owner" }), ada: person() },
    },
  },
  async ({ people }) => {
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const status = await owner.calls.organization.getEnterprise()
    assert.equal(status.ofOne, true, "a fresh gateway is alone in its enterprise of one")
    assert.equal(
      status.role,
      "admin",
      "the organization's admin administers its enterprise of one",
    )
    assert.equal(status.organizations.length, 1)
    const own = status.organizations[0]
    assert.ok(
      own?.yours && own.state === "joined",
      "the one organization is this one, joined",
    )
    assert.equal(status.view.fresh, true, "the embedded authority keeps the view fresh")
    assert.ok(status.view.ageMs <= status.view.maxAgeMs)
    const seen = await ada.calls.organization.getEnterprise()
    assert.equal(seen.enterpriseId, status.enterpriseId)
    assert.equal(seen.role, "member", "a member is a member of the enterprise of one")
    const choices = await ada.calls.organization.listOwners()
    assert.ok(choices.owners.length > 0, "a member's work is offered as before")
  },
)
