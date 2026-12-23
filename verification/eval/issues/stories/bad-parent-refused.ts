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
        (await client.calls.issues.create({ projectId: "default", title: "Level 1" }))
          .issue,
      ]
      while (chain.length < MAX_DEPTH)
        chain.push(
          (
            await client.calls.issues.create({
              projectId: "default",
              title: `Level ${chain.length + 1}`,
              parent: chain.at(-1)!.issueId,
            })
          ).issue,
        )
      const tooDeep = await refusal(
        client.calls.issues
          .create({
            projectId: "default",
            title: "Level 9",
            parent: chain.at(-1)!.issueId,
          })
          .then(({ issue }) => issue),
      )
      assert.equal(tooDeep?.code, "issue_parent_too_deep")
      const top = (await client.calls.issues.get({ issue: chain[0].issueId })).issue
      const loop = await refusal(
        client.calls.issues
          .update({ issue: top.issueId, version: top.version, parent: chain[2].issueId })
          .then(({ issue }) => issue),
      )
      assert.equal(loop?.code, "issue_parent_cycle")
      const after = (await client.calls.issues.get({ issue: top.issueId })).issue
      assert.equal(after.version, top.version)
      assert.equal(after.parentId, undefined)
      const titles = (await everyIssue(client)).map((card) => card.title)
      assert.ok(!titles.includes("Level 9"), "the refused level 9 issue was opened")
    })
  },
)
