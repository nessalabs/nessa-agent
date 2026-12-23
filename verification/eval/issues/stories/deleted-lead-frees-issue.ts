import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { waitForBrief } from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"

export default story(
  {
    rule: "ILEAD-006",
    scenario: "deleted-lead-frees-the-issue",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    await asOwner(people, async (client) => {
      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Deleted lead frees this issue",
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      const leadId = created.lead?.threadId
      assert.ok(leadId, "created issue has no lead thread")
      await waitForBrief(client, leadId, created, abort)

      await client.calls.sessions.delete({ conversationId: leadId })
      const freedComment = "Comment after the lead was deleted."
      await client.calls.issues.addComment({ issue: created.issueId, body: freedComment })

      const read = await waitFor(
        () => client.calls.issues.get({ issue: created.issueId }),
        (current) => current.issue.lead === undefined && current.issue.status === "todo",
        abort,
        "deleted lead to free the issue",
      )
      assert.equal(read.issue.lead, undefined)
      assert.equal(read.issue.status, "todo")
      assert.ok(
        read.entries.some((each) => each.body === freedComment),
        "comment after delete missing from timeline",
      )
    })
  },
)
