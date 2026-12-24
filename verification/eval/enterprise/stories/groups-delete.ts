import assert from "node:assert/strict"
import { gateway, nessaClient, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"

export default story(
  {
    rule: "GROUP-002",
    scenario: "root-and-parent-kept",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ people }) => {
    const { groupRefusal } = await nessaClient()
    const owner = await people.owner.client()
    const before = await owner.organization.listGroups()
    const root = before.items.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const parent = await owner.organization.createGroup({
      ifRevision: before.revision,
      parentId: root.groupId,
      name: "parent",
    })
    const child = await owner.organization.createGroup({
      ifRevision: parent.revision,
      parentId: parent.groupId,
      name: "child",
    })
    assert.equal(
      await refused(
        owner.organization.deleteGroup({
          ifRevision: child.revision,
          groupId: parent.groupId,
        }),
        groupRefusal,
      ),
      "group_has_children",
    )
    assert.equal(
      await refused(
        owner.organization.deleteGroup({
          ifRevision: child.revision,
          groupId: root.groupId,
        }),
        groupRefusal,
      ),
      "group_root_fixed",
    )
    const kept = await owner.organization.listGroups()
    assert.equal(kept.revision, child.revision, "a refused delete changes nothing")
    assert.deepEqual(
      kept.items.map((group) => group.groupId).sort(),
      [
        ...before.items.map((group) => group.groupId),
        parent.groupId,
        child.groupId,
      ].sort(),
    )
  },
)
