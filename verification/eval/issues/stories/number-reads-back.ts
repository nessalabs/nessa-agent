import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "ISSUE-001",
    scenario: "number-reads-back-to-its-issue",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ people, seed }) => {
    await asOwner(people, async (client) => {
      const opened = []
      for (let index = 0; index < 3 + (seed % 3); index += 1)
        opened.push(
          (
            await client.calls.issues.create({
              projectId: "default",
              title: `Read back ${index}`,
            })
          ).issue,
        )
      for (let index = 1; index < opened.length; index += 1)
        assert.ok(
          opened[index].number > opened[index - 1].number,
          `#${opened[index].number} opened after #${opened[index - 1].number}`,
        )
      for (const issue of opened) {
        const read = await client.calls.issues.get({ issue: String(issue.number) })
        assert.equal(read.issue.issueId, issue.issueId, `#${issue.number} reads back`)
        assert.equal(read.issue.title, issue.title)
      }
    })
  },
)
