import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "ISSUE-006",
    scenario: "paged-timeline-shows-each-entry-once",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ people, seed }) => {
    await asOwner(people, async (client) => {
      const issue = (
        await client.calls.issues.create({ projectId: "default", title: "Timeline" })
      ).issue
      const written: string[] = []
      const sizes = [40, 2048, 9000]
      for (let index = 0; index < 40 + (seed % 7); index += 1)
        written.push(
          (
            await client.calls.issues.addComment({
              issue: issue.issueId,
              body: `${index} ${"x".repeat(sizes[(seed + index) % sizes.length])}`,
            })
          ).entryId,
        )
      const pages: string[][] = []
      let before: string | undefined
      for (;;) {
        const page = await client.calls.issues.get({
          issue: issue.issueId,
          ...(before === undefined ? {} : { before }),
        })
        pages.unshift(page.entries.map((entry) => entry.entryId))
        if (!page.moreEntries || page.entries.length === 0) break
        before = page.entries[0].entryId
      }
      assert.ok(pages.length > 1, "the timeline fit one page, so nothing was paged")
      const all = pages.flat()
      assert.equal(new Set(all).size, all.length, "an entry showed on two pages")
      assert.deepEqual(
        all.filter((id) => written.includes(id)),
        written,
        "every comment, once, in the order written",
      )
    })
  },
)
