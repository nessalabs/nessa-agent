import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import {
  LATE_REFUSALS,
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
    scenario: "old-lead-late-write-is-refused",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    await asOwner(people, async (client) => {
      const nextLead = randomUUID()
      await newChat(client, { conversationId: nextLead, agent: LEAD_AGENT })
      await sendAndSettle(client, nextLead, "Ready to take over", new Set(), abort)

      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Old lead late write refused",
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      const oldLead = created.lead?.threadId
      assert.ok(oldLead, "created issue has no lead thread")
      const oldBrief = await waitForBrief(client, oldLead, created, abort)
      const oldSeen = new Set(oldBrief.messages.map((each) => each.executionId))

      const beforeHand = await client.calls.issues.get({ issue: created.issueId })
      const handed = (
        await client.calls.issues.setLead({
          issue: created.issueId,
          version: beforeHand.issue.version,
          threadId: nextLead,
        })
      ).issue
      await waitForBrief(client, nextLead, handed, abort)
      const afterHand = await client.calls.issues.get({ issue: created.issueId })
      const handedAt = afterHand.entries.findIndex(
        (each) => each.event?.change === "handedTo" && each.event.threadId === nextLead,
      )
      assert.ok(handedAt >= 0, "timeline has no handedTo event")

      await agent.queueTurn({
        steps: [
          issueTool(
            "post_to_issue",
            { issueId: created.issueId, body: "A late note from the old lead." },
            "post",
            true,
          ),
          issueTool(
            "move_issue",
            {
              issueId: created.issueId,
              version: beforeHand.issue.version,
              to: "review",
            },
            "move",
            true,
          ),
          { do: "text", chunks: ["Issue late: ", "\npost=${post}\nmove=${move}"] },
          { do: "end" },
        ],
      })
      const { turn } = await sendAndSettle(
        client,
        oldLead,
        "Try a late post and move",
        oldSeen,
        abort,
      )
      const said = parseTagged(turnText(turn), "Issue late: ")
      assert.ok(said, "old lead turn did not report tool outputs")
      for (const name of ["post", "move"]) {
        const result = (Object.hasOwn(said, name) ? said[name] : undefined) as
          { error?: string } | undefined
        assert.ok(
          typeof result?.error === "string" && LATE_REFUSALS.includes(result.error),
          `old lead late ${name} answered ${JSON.stringify(result)}`,
        )
      }
      const afterLate = await client.calls.issues.get({ issue: created.issueId })
      const lateEntries = afterLate.entries
        .slice(handedAt + 1)
        .filter((each) => each.author.kind === "thread" && each.author.id === oldLead)
      assert.equal(lateEntries.length, 0, "old lead wrote entries after hand-off")
      assert.equal(afterLate.issue.version, afterHand.issue.version)
      assert.equal(afterLate.issue.status, afterHand.issue.status)
      assert.equal(afterLate.issue.lead?.threadId, nextLead)
    })
  },
)
