import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"
import { createLedIssueWithAsk } from "../window/decisions.ts"

export default story(
  {
    rule: "IDEC-001",
    scenario: "question-on-an-issue-is-a-decision",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    await asOwner(people, async (client) => {
      const asked = await createLedIssueWithAsk(
        client,
        agent,
        {
          title: "Question on issue is a Decision",
          question: "Ship the Safari fix first?",
          choices: [
            { label: "Safari first", consequence: "Safari export is fixed first." },
            { label: "Firefox first", consequence: "Firefox upload is fixed first." },
          ],
          recommended: 0,
          reason: "Most reports come from Safari.",
        },
        abort,
      )
      assert.match(asked.entryId, /^ent_[0-9a-f]{32}$/)
      const read = await client.calls.issues.get({ issue: asked.issueId })
      const entry = read.entries.find((each) => each.entryId === asked.entryId)
      assert.equal(entry?.intent, "question")
      assert.equal(entry?.decision?.decisionId, asked.askId)
      assert.equal(entry?.decision?.threadId, asked.leadId)

      const { decisions } = await client.calls.sessions.listDecisions({
        conversationId: asked.leadId,
      })
      assert.ok(
        decisions.some((each) => each.ask.askId === asked.askId),
        "question is not listed as a Decision in the lead conversation",
      )
    })
  },
)
