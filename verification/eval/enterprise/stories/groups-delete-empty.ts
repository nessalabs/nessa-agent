import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "GROUP-002",
    scenario: "empty-groups-deleted",
    needs: ["world.local"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people }) => {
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
    const gone = await owner.organization.deleteGroup({
      ifRevision: child.revision,
      groupId: child.groupId,
    })
    await owner.organization.deleteGroup({
      ifRevision: gone.revision,
      groupId: parent.groupId,
    })
    const after = await owner.organization.listGroups()
    assert.deepEqual(
      after.items.map((group) => group.groupId).sort(),
      before.items.map((group) => group.groupId).sort(),
    )
  },
)
