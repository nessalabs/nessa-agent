import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { sendAndSettle, waitForBrief } from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"

export default story(
  {
    rule: "ILEAD-005",
    scenario: "comment-before-a-kill-reaches-the-lead-once",
    needs: [...WITH_PROJECTS, "fault.kill"],
    world: agentWorld(),
  },
  async ({ world, people, abort }) => {
    const marker = "ic-before-kill"
    const { leadId, seen } = await asOwner(people, async (client) => {
      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Comment before gateway kill",
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      const lead = created.lead?.threadId
      assert.ok(lead, "created issue has no lead thread")
      const briefView = await waitForBrief(client, lead, created, abort)
      await client.calls.issues.addComment({
        issue: created.issueId,
        body: `${marker} before the crash`,
      })
      return {
        leadId: lead,
        seen: new Set(briefView.messages.map((each) => each.executionId)),
      }
    })

    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")

    await asOwner(people, async (client) => {
      await waitFor(
        async () =>
          (await client.calls.sessions.get({ conversationId: leadId })).notes ?? [],
        (notes) =>
          notes.some(
            (n) =>
              n.text.includes(`${marker} `) &&
              (n.deliveryState === "pending" || n.deliveryState === "assigned"),
          ),
        abort,
        "comment before kill to reach lead after restart",
      )
      await sendAndSettle(client, leadId, "Take note after restart", seen, abort)
      const notes = (
        (await client.calls.sessions.get({ conversationId: leadId })).notes ?? []
      ).filter((n) => n.text.includes(`${marker} `))
      assert.equal(notes.length, 1, `expected 1 note, saw ${notes.length}`)
      assert.equal(notes[0]?.deliveryState, "assigned")
    })
  },
)
