import assert from "node:assert/strict"
import { gateway, person, story } from "../../src/index.ts"
import { codeOf } from "../refusal.ts"

export default story(
  {
    rule: "GROUP-001",
    scenario: "two-admins-one-revision",
    needs: ["world.local"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }), ada: person({ role: "admin" }) },
    },
  },
  async ({ people }) => {
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const before = await owner.groups.list()
    const root = before.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const team = await owner.groups.create(before.revision, root.id, "team")
    const renames = await Promise.allSettled([
      owner.groups.rename(team.revision, team.groupId, "by owner"),
      ada.groups.rename(team.revision, team.groupId, "by ada"),
    ])
    const saved = renames.flatMap((each) =>
      each.status === "fulfilled" ? [each.value] : [],
    )
    const refused = renames.flatMap((each) =>
      each.status === "rejected" ? [each.reason as unknown] : [],
    )
    assert.equal(saved.length, 1, "exactly one rename is saved")
    assert.deepEqual(refused.map(codeOf), ["revision_conflict"])
    const named = (refused[0] as { details?: { revision?: number } }).details?.revision
    assert.equal(named, saved[0].revision, "the refusal names the revision now")
    const after = await ada.groups.list()
    assert.equal(after.revision, saved[0].revision)
    const renamed = after.groups.find((group) => group.id === team.groupId)
    assert.ok(
      renamed && ["by owner", "by ada"].includes(renamed.name),
      `the team is named ${renamed?.name}`,
    )
  },
)
