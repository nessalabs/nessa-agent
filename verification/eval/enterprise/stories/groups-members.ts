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
    const listed = await owner.calls.organization.listGroups()
    const root = listed.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const team = await owner.calls.organization.createGroup({
      revision: listed.revision,
      parentId: root.id,
      name: "team",
    })
    const offeredBefore = await ada.calls.organization.listOwners()
    assert.ok(
      !offeredBefore.owners.some((choice) => choice.owner.id === team.groupId),
      "a team ada is not in is not offered to ada",
    )
    const joined = await owner.calls.organization.addGroupMember({
      revision: team.revision,
      groupId: team.groupId,
      membershipId,
    })
    assert.deepEqual(
      (
        await owner.calls.organization.listGroupMembers({ groupId: team.groupId })
      ).members.map((each) => each.membershipId),
      [membershipId],
    )
    const offered = await ada.calls.organization.listOwners()
    assert.ok(
      offered.owners.some((choice) => choice.owner.id === team.groupId),
      "ada is offered the team ada was put in",
    )
    await owner.calls.organization.removeGroupMember({
      revision: joined.revision,
      groupId: team.groupId,
      membershipId,
    })
    assert.deepEqual(
      (await owner.calls.organization.listGroupMembers({ groupId: team.groupId }))
        .members,
      [],
    )
    const offeredAfter = await ada.calls.organization.listOwners()
    assert.ok(
      !offeredAfter.owners.some((choice) => choice.owner.id === team.groupId),
      "ada is no longer offered the team ada left",
    )
  },
)
