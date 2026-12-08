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
    const session = await owner.auth.session()
    const listed = await owner.groups.list()
    const root = listed.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const team = await owner.groups.create(listed.revision, root.id, "team")
    const joined = await owner.groups.addMember(
      team.revision,
      team.groupId,
      session.membershipId,
    )
    const members = (await owner.groups.members(team.groupId)).members
    assert.deepEqual(
      members.map((each) => [each.membershipId, each.principalId]),
      [[session.membershipId, session.principalId]],
      "the group holds the admin's own person",
    )
    const offered = await owner.channels.ownerChoices()
    assert.ok(
      offered.owners.some((choice) => choice.owner.id === team.groupId),
      "the admin is offered the group they joined",
    )
    await owner.groups.removeMember(joined.revision, team.groupId, session.membershipId)
    assert.deepEqual((await owner.groups.members(team.groupId)).members, [])
  },
)
