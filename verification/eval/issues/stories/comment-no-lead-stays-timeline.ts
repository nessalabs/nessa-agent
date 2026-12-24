import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "ILEAD-004",
    scenario: "comment-with-no-lead-stays-in-the-timeline",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ people }) => {
    await asOwner(people, async (client) => {
      const opened = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Unled issue keeps comments",
        })
      ).issue
      assert.equal(opened.lead, undefined)
      const body = "Comment while nobody leads this issue."
      const ack = await client.calls.issues.addComment({ issue: opened.issueId, body })
      assert.ok(ack.entryId, "comment returned no entryId")
      const read = await client.calls.issues.get({ issue: opened.issueId })
      const entry = read.entries.find((each) => each.entryId === ack.entryId)
      assert.equal(entry?.kind, "comment")
      assert.equal(entry?.author.kind, "person")
      assert.equal(entry?.body, body)
    })
  },
)
