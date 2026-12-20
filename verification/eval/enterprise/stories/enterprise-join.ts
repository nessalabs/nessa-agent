import assert from "node:assert/strict"
import { enterprise, enterpriseOf, story } from "../../src/index.ts"

export default story(
  {
    rule: "ENTORG-008",
    scenario: "join-two-orgs",
    needs: ["world.local", "enterprise.authority"],
    world: { gateway: enterprise({ joined: false, secondOrg: true }) },
  },
  async ({ world }) => {
    const harness = enterpriseOf(world)
    try {
      const [a, b] = harness.orgs
      assert.ok(
        a !== undefined && b !== undefined,
        "fixture provisions two organizations",
      )

      const rowsBefore = await harness.rows()
      const servedBefore = rowsBefore.find((row) => row.enterprise === harness.enterprise)
      assert.deepEqual(servedBefore?.orgs ?? [], [], "no organizations are joined yet")

      const inviteA = await harness.invite(a.organization)
      const inviteB = await harness.invite(b.organization)

      const joinA = await harness.call(a.organization, "enterprise.join", {
        acceptance: {
          invite: inviteA.inviteId,
          enterprise: harness.enterprise,
          organization: a.organization,
          currentEnterprise: a.ofOne,
          keys: [a.key],
          origin: null,
          people: [],
        },
      })
      assert.equal(joinA.kind, "committed", `join A failed: ${JSON.stringify(joinA)}`)

      const joinB = await harness.call(b.organization, "enterprise.join", {
        acceptance: {
          invite: inviteB.inviteId,
          enterprise: harness.enterprise,
          organization: b.organization,
          currentEnterprise: b.ofOne,
          keys: [b.key],
          origin: null,
          people: [],
        },
      })
      assert.equal(joinB.kind, "committed", `join B failed: ${JSON.stringify(joinB)}`)

      const servedAfter = (await harness.rows()).find(
        (row) => row.enterprise === harness.enterprise,
      )
      assert.deepEqual(
        servedAfter?.orgs.map((org) => [org.organization, org.state]),
        [
          [a.organization, "joined"],
          [b.organization, "joined"],
        ],
      )

      const viewA = await harness.view(a.organization)
      const viewB = await harness.view(b.organization)
      assert.equal(viewA.kind, "view", `view A failed: ${JSON.stringify(viewA)}`)
      assert.equal(viewB.kind, "view", `view B failed: ${JSON.stringify(viewB)}`)

      const duplicateInvite = await harness.invite(a.organization)
      const secondJoinA = await harness.call(a.organization, "enterprise.join", {
        acceptance: {
          invite: duplicateInvite.inviteId,
          enterprise: harness.enterprise,
          organization: a.organization,
          currentEnterprise: a.ofOne,
          keys: [a.key],
          origin: null,
          people: [],
        },
      })
      assert.equal(
        secondJoinA.kind,
        "error",
        `re-joining while already joined must fail: ${JSON.stringify(secondJoinA)}`,
      )

      const leftA = await harness.leave(a.organization)
      assert.equal(leftA.kind, "committed", `leave A failed: ${JSON.stringify(leftA)}`)
      const servedLeaving = (await harness.rows()).find(
        (row) => row.enterprise === harness.enterprise,
      )
      const orgARow = servedLeaving?.orgs.find(
        (org) => org.organization === a.organization,
      )
      assert.equal(orgARow?.state, "leaving")
    } finally {
      await harness.calm()
    }
  },
)
