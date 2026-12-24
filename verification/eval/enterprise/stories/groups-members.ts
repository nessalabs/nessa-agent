import assert from "node:assert/strict"
import { gateway, person, story } from "../../src/index.ts"

export default story(
  {
    rule: "GROUP-003",
    scenario: "people-in-and-out",
    needs: ["world.local"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }), ada: person() },
    },
  },
  async ({ people }) => {
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const membershipId = people.ada.membershipId
    assert.ok(membershipId, "a member has a membership")
    const listed = await owner.organization.listGroups()
    const root = listed.items.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const team = await owner.organization.createGroup({
      ifRevision: listed.revision,
      parentId: root.groupId,
      name: "team",
    })
    const offeredBefore = await ada.organization.listOwners()
    assert.ok(
      !offeredBefore.items.some((choice) => choice.owner.id === team.groupId),
      "a team ada is not in is not offered to ada",
    )
    const joined = await owner.organization.addGroupMember({
      ifRevision: team.revision,
      groupId: team.groupId,
      membershipId,
    })
    assert.deepEqual(
      (await owner.organization.listGroupMembers({ groupId: team.groupId })).items.map(
        (each) => each.membershipId,
      ),
      [membershipId],
    )
    const offered = await ada.organization.listOwners()
    assert.ok(
      offered.items.some((choice) => choice.owner.id === team.groupId),
      "ada is offered the team ada was put in",
    )
    await owner.organization.removeGroupMember({
      ifRevision: joined.revision,
      groupId: team.groupId,
      membershipId,
    })
    assert.deepEqual(
      (await owner.organization.listGroupMembers({ groupId: team.groupId })).items,
      [],
    )
    const offeredAfter = await ada.organization.listOwners()
    assert.ok(
      !offeredAfter.items.some((choice) => choice.owner.id === team.groupId),
      "ada is no longer offered the team ada left",
    )
  },
)
