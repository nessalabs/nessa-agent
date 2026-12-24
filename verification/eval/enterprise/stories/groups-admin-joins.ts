import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"

export default story(
  {
    rule: "GROUP-003",
    scenario: "admin-puts-self-in",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ people }) => {
    const owner = await people.owner.client()
    const window = await people.owner.app()
    const surface = await window.calls.connection.get()
    const person = await owner.calls.connection.get()
    assert.notEqual(
      surface.membershipId,
      person.membershipId,
      "the window signs in as its own surface",
    )
    const listed = await owner.calls.organization.listGroups()
    const [root] = listed.groups
    assert.ok(root && root.parentId === null, "the groups are listed root first")
    const team = await owner.calls.organization.createGroup({
      revision: listed.revision,
      parentId: root.id,
      name: "team",
    })
    const offeredFor = async () =>
      (await window.calls.organization.listOwners()).owners.some(
        (choice) => choice.owner.id === team.groupId,
      )
    assert.equal(
      await offeredFor(),
      false,
      "a group the admin is not in is not offered to them",
    )
    const joined = await window.calls.organization.addGroupMember({
      revision: team.revision,
      groupId: team.groupId,
      membershipId: surface.membershipId,
    })
    const members = (
      await owner.calls.organization.listGroupMembers({ groupId: team.groupId })
    ).members
    assert.deepEqual(
      members.map((each) => [each.membershipId, each.principalId]),
      [[person.membershipId, person.principalId]],
      "the group holds the person the window stands for",
    )
    assert.equal(await offeredFor(), true, "the admin is offered the group they joined")
    await window.calls.organization.removeGroupMember({
      revision: joined.revision,
      groupId: team.groupId,
      membershipId: surface.membershipId,
    })
    assert.deepEqual(
      (await owner.calls.organization.listGroupMembers({ groupId: team.groupId }))
        .members,
      [],
    )
    assert.equal(
      await offeredFor(),
      false,
      "the admin is no longer offered the group they left",
    )
  },
)
