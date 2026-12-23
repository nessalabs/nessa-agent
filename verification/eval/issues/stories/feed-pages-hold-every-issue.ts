import assert from "node:assert/strict"
import type { IssueCard } from "@nessa/client/internal"
import { story } from "../../src/index.ts"
import { asOwner, everyIssue, inAnotherWindow } from "../client.ts"
import { follow } from "../feed.ts"
import { CLOSED } from "../invariants/cards.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default story(
  {
    rule: "IFEED-001",
    scenario: "pages-and-frames-hold-every-issue",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ people, seed, abort }) => {
    await inAnotherWindow(people, (reader) =>
      asOwner(people, async (writer) => {
        for (let index = 0; index < 270 + (seed % 9); index += 1)
          await writer.issues.create({ projectId: "default", title: `Before ${index}` })
        const feed = await follow(reader, "default")
        const held = new Map<string, IssueCard>()
        const apply = (card: IssueCard) => {
          const known = held.get(card.issueId)
          if (known === undefined || known.changeSeq < card.changeSeq)
            held.set(card.issueId, card)
        }
        let cursor: { number: number } | undefined
        let pageIndex = 0
        for (;;) {
          const page = await reader.issues.page(
            feed.subscription.id,
            cursor === undefined ? {} : { cursor },
          )
          page.issues.forEach(apply)
          const paged = [...held.values()]
          const edited = paged[(seed + pageIndex) % paged.length]
          const closed = paged[(seed + pageIndex + 1) % paged.length]
          if (edited !== undefined && closed !== undefined && edited !== closed) {
            const now = (await writer.issues.read(edited.issueId)).issue
            await writer.issues.update({
              issue: now.issueId,
              version: now.version,
              title: `Edited after page ${pageIndex}`,
            })
            const shut = (await writer.issues.read(closed.issueId)).issue
            if (!CLOSED.has(shut.status))
              await writer.issues.setStatus({
                issue: shut.issueId,
                version: shut.version,
                action: "close",
              })
          }
          pageIndex += 1
          if (page.complete || page.cursor === undefined) break
          cursor = page.cursor
        }
        const last = await writer.issues.create({ projectId: "default", title: "After" })
        await feed.until(
          () => feed.frames.some((frame) => frame.cursor.changeSeq >= last.changeSeq),
          abort,
          "the last write's frame",
        )
        let at = feed.subscription.head
        for (const frame of feed.frames) {
          assert.deepEqual(
            frame.after,
            at,
            "a frame did not start where the last one ended",
          )
          at = frame.cursor
          frame.issues.forEach(apply)
        }
        assert.ok(
          pageIndex > 1,
          "the issues fit one page, so nothing changed while paging",
        )
        const shown = [...held.values()].filter((card) => !CLOSED.has(card.status))
        const truth = (await everyIssue(writer, "default")).filter(
          (card) => !CLOSED.has(card.status),
        )
        const view = (cards: readonly IssueCard[]) =>
          cards
            .map((card) => [card.number, card.title, card.status] as const)
            .sort((a, b) => a[0] - b[0])
        assert.deepEqual(view(shown), view(truth))
        await feed.subscription.close()
      }),
    )
  },
)
