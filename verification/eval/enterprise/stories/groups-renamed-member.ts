import assert from "node:assert/strict"
import { gateway, person, story } from "../../src/index.ts"

export default story(
  {
    rule: "GROUP-003",
    scenario: "a-renamed-member",
    needs: ["world.local"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }), ada: person() },
    },
  },
  async ({ people }) => {
    const owner = await people.owner.client()
    const membershipId = people.ada.membershipId
    const listed = await owner.organization.listGroups()
    const root = listed.items.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    for (const name of ["Ada Lovelace", "Ada King"]) {
      const before = await owner.organization.listGroupMembers({ groupId: root.groupId })
      const ada = before.items.find((each) => each.membershipId === membershipId)
      assert.ok(ada, "the root lists everybody")
      await owner.organization.renamePerson({
        ifRevision: before.revision,
        principalId: ada.principalId,
        displayName: name,
      })
      const after = await owner.organization.listGroupMembers({ groupId: root.groupId })
      assert.equal(
        after.items.find((each) => each.membershipId === membershipId)?.displayName,
        name,
      )
    }
  },
)
