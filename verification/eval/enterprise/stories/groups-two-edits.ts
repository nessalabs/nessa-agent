import assert from "node:assert/strict"
import { gateway, nessaClient, story } from "../../src/index.ts"

export default story(
  {
    rule: "GROUP-001",
    scenario: "two-edits-one-revision",
    needs: ["world.local"],
    world: {
      gateway: gateway.local(),
    },
  },
  async ({ people }) => {
    const { groupRefusal, Refusal } = await nessaClient()
    const owner = await people.owner.client()
    const window = await people.owner.app()
    const before = await owner.calls.organization.listGroups()
    const [root] = before.groups
    assert.ok(root && root.parentId === null, "the groups are listed root first")
    const team = await window.calls.organization.createGroup({
      revision: before.revision,
      parentId: root.id,
      name: "team",
    })
    const renames = await Promise.allSettled([
      owner.calls.organization.renameGroup({
        revision: team.revision,
        groupId: team.groupId,
        name: "first",
      }),
      window.calls.organization.renameGroup({
        revision: team.revision,
        groupId: team.groupId,
        name: "second",
      }),
    ])
    const saved = renames.flatMap((each) =>
      each.status === "fulfilled" ? [each.value] : [],
    )
    const refused = renames.flatMap((each) =>
      each.status === "rejected" ? [each.reason as unknown] : [],
    )
    assert.equal(saved.length, 1, "exactly one rename is saved")
    assert.deepEqual(
      refused.map((error) => {
        const code = groupRefusal(error)
        if (code === undefined) throw error
        return code
      }),
      ["revision_conflict"],
    )
    const [conflict] = refused
    assert.ok(conflict instanceof Refusal)
    const named = (conflict.details as { revision?: number } | undefined)?.revision
    assert.equal(named, saved[0].revision, "the refusal names the revision now")
    const after = await owner.calls.organization.listGroups()
    assert.equal(after.revision, saved[0].revision)
    const renamed = after.groups.find((group) => group.id === team.groupId)
    assert.ok(
      renamed && ["first", "second"].includes(renamed.name),
      `the team is named ${renamed?.name}`,
    )
  },
)
