import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "GROUP-002",
    scenario: "empty-groups-deleted",
    needs: ["world.local"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ people }) => {
    const owner = await people.owner.client()
    const before = await owner.groups.list()
    const root = before.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const parent = await owner.groups.create(before.revision, root.id, "parent")
    const child = await owner.groups.create(parent.revision, parent.groupId, "child")
    const gone = await owner.groups.delete(child.revision, child.groupId)
    await owner.groups.delete(gone.revision, parent.groupId)
    const after = await owner.groups.list()
    assert.deepEqual(
      after.groups.map((group) => group.id).sort(),
      before.groups.map((group) => group.id).sort(),
    )
  },
)
