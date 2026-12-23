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
    const before = await owner.calls.organization.listGroups()
    const root = before.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const parent = await owner.calls.organization.createGroup({
      revision: before.revision,
      parentId: root.id,
      name: "parent",
    })
    const child = await owner.calls.organization.createGroup({
      revision: parent.revision,
      parentId: parent.groupId,
      name: "child",
    })
    const gone = await owner.calls.organization.deleteGroup({
      revision: child.revision,
      groupId: child.groupId,
    })
    await owner.calls.organization.deleteGroup({
      revision: gone.revision,
      groupId: parent.groupId,
    })
    const after = await owner.calls.organization.listGroups()
    assert.deepEqual(
      after.groups.map((group) => group.id).sort(),
      before.groups.map((group) => group.id).sort(),
    )
  },
)
