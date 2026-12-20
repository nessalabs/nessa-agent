import assert from "node:assert/strict"
import { enterprise, enterpriseOf, person, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "ENTORG-008",
    scenario: "join-two-orgs",
    needs: ["world.local", "enterprise.authority", "enterprise.link"],
    world: {
      gateway: enterprise({ joined: false, secondOrg: true }),
      people: { owner: person({ role: "owner" }) },
    },
  },
  async ({ world, people, abort }) => {
    const harness = enterpriseOf(world)
    try {
      assert.ok(harness.secondOrg, "enterprise world includes a second organization")
      const ownerA = await people.owner.client()
      const ownerB = await harness.secondOrg.owner()
      try {
        const beforeA = await ownerA.enterprise.status()
        const beforeB = await ownerB.enterprise.status()
        assert.equal(beforeA.ofOne, true, "org A starts as an enterprise of one")
        assert.equal(beforeB.ofOne, true, "org B starts as an enterprise of one")

        const ownBeforeA = beforeA.organizations.find((org) => org.yours)
        const ownBeforeB = beforeB.organizations.find((org) => org.yours)
        assert.ok(ownBeforeA, "org A identifies itself before join")
        assert.ok(ownBeforeB, "org B identifies itself before join")

        const inviteA = await harness.invite(ownBeforeA.name)
        const inviteB = await harness.invite(ownBeforeB.name)

        const inspectedA = await ownerA.enterprise.inspectInvite({
          token: inviteA.token,
        })
        assert.equal(inspectedA.enterprise, harness.enterprise)
        assert.ok(inspectedA.fingerprint.length > 0, "invite exposes a TOFU fingerprint")

        const joinedA = await ownerA.enterprise.join({ token: inviteA.token })
        assert.equal(joinedA.state, "joined")
        assert.equal(joinedA.enterprise, harness.enterprise)

        const joinedB = await ownerB.enterprise.join({ token: inviteB.token })
        assert.equal(joinedB.state, "joined")
        assert.equal(joinedB.enterprise, harness.enterprise)

        const afterA = await waitFor(
          () => ownerA.enterprise.status(),
          (status) =>
            status.ofOne === false &&
            status.enterpriseId === harness.enterprise &&
            status.organizations.filter((org) => org.state === "joined").length >= 2,
          abort,
          "org A sees both joined organizations in its served enterprise view",
        )
        const afterB = await waitFor(
          () => ownerB.enterprise.status(),
          (status) =>
            status.ofOne === false &&
            status.enterpriseId === harness.enterprise &&
            status.organizations.filter((org) => org.state === "joined").length >= 2,
          abort,
          "org B sees both joined organizations in its served enterprise view",
        )

        const orgIdsA = afterA.organizations.map((org) => org.organizationId).sort()
        const orgIdsB = afterB.organizations.map((org) => org.organizationId).sort()
        assert.deepEqual(
          orgIdsA,
          orgIdsB,
          "both gateways see the same joined organizations in their views",
        )

        const leftA = await ownerA.enterprise.leave()
        assert.equal(leftA.state, "leaving")
      } finally {
        ownerB.close()
      }
    } finally {
      await harness.calm()
    }
  },
)
