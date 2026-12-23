import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import {
  ISSUE_BRIEF_HEAD,
  issueTool,
  parseTagged,
  turnText,
  waitForBrief,
} from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ILEAD-001",
    scenario: "new-lead-runs-its-brief-once",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    await asOwner(people, async (client) => {
      await agent.queueTurn({
        steps: [
          issueTool("my_issues", {}, "mine"),
          { do: "text", chunks: ["Issue briefed: ", "\nmine=${mine}"] },
          { do: "end" },
        ],
      })
      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Brief the new lead once",
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      const leadId = created.lead?.threadId
      assert.ok(leadId, "issue opened with startLead has no lead thread")
      assert.equal(created.status, "working")
      const view = await waitForBrief(client, leadId, created, abort)
      const briefTurn = view.messages.find((each) =>
        each.userText.includes(ISSUE_BRIEF_HEAD),
      )
      assert.ok(briefTurn, "brief turn not found")
      const mine = parseTagged(turnText(briefTurn), "Issue briefed: ")?.mine as
        { issues?: { issueId?: string; yourRole?: string }[] } | undefined
      assert.ok(
        mine?.issues?.some(
          (each) => each.issueId === created.issueId && each.yourRole === "lead",
        ),
        `my_issues did not list ${created.issueId} as lead: ${JSON.stringify(mine)}`,
      )
      const helperId = randomUUID()
      await newChat(client, { conversationId: helperId, agent: LEAD_AGENT })
      const current = await client.calls.issues.get({ issue: created.issueId })
      await client.calls.issues.setHelper({
        issue: created.issueId,
        version: current.issue.version,
        threadId: helperId,
        helping: true,
      })
      const helperView = await client.calls.sessions.get({ conversationId: helperId })
      assert.equal(
        helperView.messages.filter((each) => each.userText.includes(ISSUE_BRIEF_HEAD))
          .length,
        0,
        "a helper thread must not be sent a brief",
      )
    })
  },
)
