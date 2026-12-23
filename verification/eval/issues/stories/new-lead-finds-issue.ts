import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import {
  issueTool,
  parseTagged,
  sendAndSettle,
  turnText,
  waitForBrief,
} from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ILEAD-003",
    scenario: "new-lead-finds-the-issue",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    await asOwner(people, async (client) => {
      const nextLead = randomUUID()
      await newChat(client, { conversationId: nextLead, agent: LEAD_AGENT })
      await sendAndSettle(client, nextLead, "Second lead thread", new Set(), abort)

      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Handed issue found by new lead",
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      assert.ok(created.lead?.threadId, "created issue has no lead thread")
      await waitForBrief(client, created.lead.threadId, created, abort)

      const beforeHand = await client.calls.issues.get({ issue: created.issueId })
      const handed = (
        await client.calls.issues.setLead({
          issue: created.issueId,
          version: beforeHand.issue.version,
          threadId: nextLead,
        })
      ).issue
      const briefView = await waitForBrief(client, nextLead, handed, abort)
      const seen = new Set(briefView.messages.map((each) => each.executionId))

      await agent.queueTurn({
        steps: [
          issueTool("my_issues", {}, "mine"),
          { do: "text", chunks: ["Issues mine: ", "\nmine=${mine}"] },
          { do: "end" },
        ],
      })
      const { turn } = await sendAndSettle(
        client,
        nextLead,
        "Find my issues after hand-off",
        seen,
        abort,
      )
      const mine = parseTagged(turnText(turn), "Issues mine: ")?.mine as
        { issues?: { issueId?: string; yourRole?: string }[] } | undefined
      assert.ok(
        mine?.issues?.some(
          (each) => each.issueId === created.issueId && each.yourRole === "lead",
        ),
        `new lead my_issues did not list ${created.issueId}: ${JSON.stringify(mine)}`,
      )
    })
  },
)
