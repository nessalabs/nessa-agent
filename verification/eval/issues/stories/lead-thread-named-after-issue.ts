import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { ISSUE_BRIEF_HEAD, waitForBrief } from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"

export default story(
  {
    rule: "ILEAD-001",
    scenario: "lead-thread-is-named-after-the-issue",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    await asOwner(people, async (client) => {
      const title = "Name the lead thread after this issue"
      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title,
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      const leadId = created.lead?.threadId
      assert.ok(leadId, "issue opened with startLead has no lead thread")
      await waitForBrief(client, leadId, created, abort)
      const listed = await waitFor(
        async () => {
          const all = await client.calls.sessions.list()
          return all.conversations.find((each) => each.conversationId === leadId)
        },
        (found) => found !== undefined && found.title === title,
        abort,
        `lead thread ${leadId} to be named "${title}"`,
      )
      assert.equal(listed?.title, title)
      assert.ok(!listed?.title?.startsWith(ISSUE_BRIEF_HEAD))
    })
  },
)
