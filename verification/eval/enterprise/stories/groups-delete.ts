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
    const before = await owner.groups.list()
    const root = before.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const parent = await owner.groups.create(before.revision, root.id, "parent")
    const child = await owner.groups.create(parent.revision, parent.groupId, "child")
    assert.equal(
      await refused(owner.groups.delete(child.revision, parent.groupId), groupRefusal),
      "group_has_children",
    )
    assert.equal(
      await refused(owner.groups.delete(child.revision, root.id), groupRefusal),
      "group_root_fixed",
    )
    const kept = await owner.groups.list()
    assert.equal(kept.revision, child.revision, "a refused delete changes nothing")
    assert.deepEqual(
      kept.groups.map((group) => group.id).sort(),
      [...before.groups.map((group) => group.id), parent.groupId, child.groupId].sort(),
    )
  },
)
