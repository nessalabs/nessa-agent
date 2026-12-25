import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, everyIssue, refusal } from "../client.ts"
import { MAX_DEPTH } from "../invariants/tree-stays-a-tree.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "ISSUE-005",
    scenario: "bad-parent-link-is-refused",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ people }) => {
    await asOwner(people, async (client) => {
      const chain = [
        (await client.issues.create({ projectId: "default", title: "Level 1" })).issue,
      ]
      while (chain.length < MAX_DEPTH)
        chain.push(
          (
            await client.issues.create({
              projectId: "default",
              title: `Level ${chain.length + 1}`,
              parentIssueId: chain.at(-1)!.issueId,
            })
          ).issue,
        )
      const tooDeep = await refusal(
        client.issues
          .create({
            projectId: "default",
            title: "Level 9",
            parentIssueId: chain.at(-1)!.issueId,
          })
          .then(({ issue }) => issue),
      )
      assert.equal(tooDeep?.code, "issue_parent_too_deep")
      const top = (await client.issues.get({ issueId: chain[0].issueId })).issue
      const loop = await refusal(
        client.issues
          .update({
            issueId: top.issueId,
            ifRevision: top.revision,
            parentIssueId: chain[2].issueId,
          })
          .then(({ issue }) => issue),
      )
      assert.equal(loop?.code, "issue_parent_cycle")
      const after = (await client.issues.get({ issueId: top.issueId })).issue
      assert.equal(after.revision, top.revision)
      assert.equal(after.parentId, undefined)
      const titles = (await everyIssue(client)).map((card) => card.title)
      assert.ok(!titles.includes("Level 9"), "the refused level 9 issue was opened")
    })
  },
)
