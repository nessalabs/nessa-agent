import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { ISSUE_UPDATE_BYTES, sendAndSettle, waitForBrief } from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"

export default story(
  {
    rule: "ILEAD-004",
    scenario: "comment-reaches-the-lead-once",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    await asOwner(people, async (client) => {
      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Comment reaches lead once",
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      const leadId = created.lead?.threadId
      assert.ok(leadId, "created issue has no lead thread")
      const briefView = await waitForBrief(client, leadId, created, abort)
      const seen = new Set(briefView.messages.map((each) => each.executionId))

      const shortMarker = "ic-short-once"
      const longMarker = "ic-long-once"
      const longBody = `${longMarker} ${"c".repeat(ISSUE_UPDATE_BYTES - longMarker.length - 1)}`
      await client.calls.issues.addComment({
        issue: created.issueId,
        body: `${shortMarker} from the person`,
      })
      await client.calls.issues.addComment({ issue: created.issueId, body: longBody })

      await waitFor(
        async () =>
          (await client.calls.sessions.get({ conversationId: leadId })).notes ?? [],
        (notes) =>
          notes.some(
            (n) => n.text.includes(`${shortMarker} `) && n.deliveryState === "pending",
          ) &&
          notes.some(
            (n) => n.text.includes(`${longMarker} `) && n.deliveryState === "pending",
          ),
        abort,
        "both person comments to queue as pending notes on the lead",
      )
      await sendAndSettle(client, leadId, "Take the queued notes", seen, abort)
      const notes =
        (await client.calls.sessions.get({ conversationId: leadId })).notes ?? []
      for (const marker of [shortMarker, longMarker]) {
        const mine = notes.filter((n) => n.text.includes(`${marker} `))
        const taken = mine.filter((n) => n.deliveryState === "assigned")
        assert.equal(taken.length, 1, `comment ${marker} taken ${taken.length} times`)
        assert.ok(
          !mine.some((n) => n.deliveryState === "pending"),
          `comment ${marker} still pending`,
        )
      }
      const longNote = notes.find((n) => n.text.includes(`${longMarker} `))
      assert.ok(
        longNote?.text.endsWith("[Cut here. The whole comment is on the issue.]"),
        "16 KiB comment note must carry the cut notice",
      )
    })
  },
)
