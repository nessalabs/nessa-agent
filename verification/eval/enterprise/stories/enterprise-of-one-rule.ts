import assert from "node:assert/strict"
import { gateway, person, story } from "../../src/index.ts"

export default story(
  {
    rule: "ENTORG-018",
    scenario: "rule-set-by-admin",
    needs: ["world.local", "enterprise.status"],
    world: {
      gateway: gateway.local({ native: true }),
      people: { owner: person({ role: "owner" }), ada: person() },
    },
  },
  async ({ people }) => {
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const first = await owner.calls.organization.getPolicy()
    assert.equal(first.chosen, false, "a new organization has the default rule")
    assert.deepEqual(first.rule, {
      directory: "listed",
      sharingOut: true,
      sharingIn: true,
    })
    const hidden = { directory: "hidden", sharingOut: true, sharingIn: false } as const
    await assert.rejects(
      ada.calls.organization.setPolicy({ revision: first.revision, rule: hidden }),
      (error: unknown) => /forbidden/.test(String(error)),
      "only an organization admin sets the rule",
    )
    const saved = await owner.calls.organization.setPolicy({
      revision: first.revision,
      rule: hidden,
    })
    assert.ok(saved.revision > first.revision)
    await assert.rejects(
      owner.calls.organization.setPolicy({ revision: first.revision, rule: null }),
      (error: unknown) => /revision_conflict/.test(String(error)),
      "a change made from an older revision is refused",
    )
    const seen = await ada.calls.organization.getPolicy()
    assert.equal(seen.chosen, true)
    assert.deepEqual(seen.rule, hidden, "every member reads the rule the admin set")
    const again = await owner.calls.organization.setPolicy({
      revision: saved.revision,
      rule: hidden,
    })
    assert.equal(again.revision, saved.revision, "the same rule writes nothing")
    const cleared = await owner.calls.organization.setPolicy({
      revision: saved.revision,
      rule: null,
    })
    const back = await owner.calls.organization.getPolicy()
    assert.equal(back.revision, cleared.revision)
    assert.equal(back.chosen, false, "clearing the rule goes back to the default")
  },
)
