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
        await client.issues.create({ projectId: "default", title: "Level 1" }),
      ]
      while (chain.length < MAX_DEPTH)
        chain.push(
          await client.issues.create({
            projectId: "default",
            title: `Level ${chain.length + 1}`,
            parent: chain.at(-1)!.issueId,
          }),
        )
      const tooDeep = await refusal(
        client.issues.create({
          projectId: "default",
          title: "Level 9",
          parent: chain.at(-1)!.issueId,
        }),
      )
      assert.equal(tooDeep?.code, "issue_parent_too_deep")
      const top = (await client.issues.read(chain[0].issueId)).issue
      const loop = await refusal(
        client.issues.update({
          issue: top.issueId,
          version: top.version,
          parent: chain[2].issueId,
        }),
      )
      assert.equal(loop?.code, "issue_parent_cycle")
      const after = (await client.issues.read(top.issueId)).issue
      assert.equal(after.version, top.version)
      assert.equal(after.parentId, undefined)
      const titles = (await everyIssue(client)).map((card) => card.title)
      assert.ok(!titles.includes("Level 9"), "the refused level 9 issue was opened")
    })
  },
)
