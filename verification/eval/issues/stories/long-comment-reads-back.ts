import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

const COMMENT_BYTES = 16 * 1024
const NEWER = 4

export default story(
  {
    rule: "ISSUE-006",
    scenario: "long-comment-reads-back-whole",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ people, seed }) => {
    await asOwner(people, async (client) => {
      const issue = (
        await client.calls.issues.create({ projectId: "default", title: "Long comment" })
      ).issue
      const head = `Seed ${seed}: the whole of it. `
      const body = head + "é".repeat(Math.floor((COMMENT_BYTES - head.length) / 2))
      const ack = await client.calls.issues.addComment({ issue: issue.issueId, body })
      for (let index = 0; index < NEWER; index += 1)
        await client.calls.issues.addComment({
          issue: issue.issueId,
          body: `${index}`.repeat(COMMENT_BYTES),
        })
      let shown
      let before: string | undefined
      do {
        const page = await client.calls.issues.get({
          issue: issue.issueId,
          ...(before === undefined ? {} : { before }),
        })
        shown = page.entries.find((entry) => entry.entryId === ack.entryId)
        if (shown !== undefined || !page.moreEntries || page.entries.length === 0) break
        before = page.entries[0].entryId
      } while (shown === undefined)
      assert.ok(shown, "the comment is on the timeline")
      assert.equal(
        shown.bodyCut,
        true,
        "a comment that does not fit beside newer ones comes cut",
      )
      assert.equal(shown.bodyBytes, Buffer.byteLength(body))
      assert.ok(
        body.startsWith(shown.body ?? "\u0000"),
        "the preview is the comment's start",
      )
      const whole = await client.calls.issues.getText({
        issue: issue.issueId,
        entryId: ack.entryId,
      })
      assert.equal(whole.text, body)
      assert.equal(whole.bytes, Buffer.byteLength(body))
    })
  },
)
