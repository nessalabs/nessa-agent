import assert from "node:assert/strict"
import { gateway, nessaClient, person, story } from "../../src/index.ts"

export default story(
  {
    rule: "GROUP-001",
    scenario: "two-admins-one-revision",
    needs: ["world.hosted"],
    world: {
      gateway: gateway.hosted(),
      people: { owner: person({ role: "owner" }), ada: person({ role: "admin" }) },
    },
  },
  async ({ people }) => {
    const { groupRefusal, Refusal } = await nessaClient()
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const before = await owner.calls.organization.listGroups()
    const root = before.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const team = await owner.calls.organization.createGroup({
      revision: before.revision,
      parentId: root.id,
      name: "team",
    })
    const renames = await Promise.allSettled([
      owner.calls.organization.renameGroup({
        revision: team.revision,
        groupId: team.groupId,
        name: "by owner",
      }),
      ada.calls.organization.renameGroup({
        revision: team.revision,
        groupId: team.groupId,
        name: "by ada",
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
    const after = await ada.calls.organization.listGroups()
    assert.equal(after.revision, saved[0].revision)
    const renamed = after.groups.find((group) => group.id === team.groupId)
    assert.ok(
      renamed && ["by owner", "by ada"].includes(renamed.name),
      `the team is named ${renamed?.name}`,
    )
  },
)
