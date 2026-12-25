import assert from "node:assert/strict"
import { gateway, person, story } from "../../src/index.ts"

export default story(
  {
    rule: "ENTORG-018",
    scenario: "rule-set-by-admin",
    needs: ["world.local", "enterprise.get"],
    world: {
      gateway: gateway.local({ native: true }),
      people: { owner: person({ role: "owner" }), ada: person() },
    },
  },
  async ({ people }) => {
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const first = await owner.organization.getPolicy()
    assert.equal(first.chosen, false, "a new organization has the default rule")
    assert.deepEqual(first.rule, {
      directory: "listed",
      sharingOut: true,
      sharingIn: true,
    })
    const hidden = { directory: "hidden", sharingOut: true, sharingIn: false } as const
    await assert.rejects(
      ada.organization.setPolicy({ ifRevision: first.revision, rule: hidden }),
      (error: unknown) => /not_allowed/.test(String(error)),
      "only an organization admin sets the rule",
    )
    const saved = await owner.organization.setPolicy({
      ifRevision: first.revision,
      rule: hidden,
    })
    assert.ok(saved.revision > first.revision)
    await assert.rejects(
      owner.organization.setPolicy({ ifRevision: first.revision, rule: null }),
      (error: unknown) => /revision_moved/.test(String(error)),
      "a change made from an older revision is refused",
    )
    const seen = await ada.organization.getPolicy()
    assert.equal(seen.chosen, true)
    assert.deepEqual(seen.rule, hidden, "every member reads the rule the admin set")
    const again = await owner.organization.setPolicy({
      ifRevision: saved.revision,
      rule: hidden,
    })
    assert.equal(again.revision, saved.revision, "the same rule writes nothing")
    const cleared = await owner.organization.setPolicy({
      ifRevision: saved.revision,
      rule: null,
    })
    const back = await owner.organization.getPolicy()
    assert.equal(back.revision, cleared.revision)
    assert.equal(back.chosen, false, "clearing the rule goes back to the default")
  },
)
