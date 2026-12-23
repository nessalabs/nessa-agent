import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, everyIssue } from "../client.ts"
import {
  ISSUE_PLAN,
  ISSUE_SPLIT_TITLE,
  issueTool,
  parseTagged,
  sendAndSettle,
  turnText,
  waitForBrief,
} from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"

export default story(
  {
    rule: "ILEAD-002",
    scenario: "lead-writes-show-on-the-issue",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    await asOwner(people, async (client) => {
      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Lead works through issue tools",
          description: "Verify plan, move to review, and split.",
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      const leadId = created.lead?.threadId
      assert.ok(leadId, "created issue has no lead thread")
      const briefView = await waitForBrief(client, leadId, created, abort)
      const seen = new Set(briefView.messages.map((each) => each.executionId))

      await agent.queueTurn({
        steps: [
          issueTool("my_issues", {}, "mine"),
          issueTool("read_issue", { issueId: "${mine.issues.0.issueId}" }, "read"),
          issueTool(
            "post_to_issue",
            { issueId: "${read.issue.issueId}", body: ISSUE_PLAN, intent: "plan" },
            "plan",
          ),
          issueTool(
            "move_issue",
            {
              issueId: "${read.issue.issueId}",
              version: "${read.issue.version}",
              to: "review",
            },
            "moved",
          ),
          issueTool("read_issue", { issueId: "${read.issue.issueId}" }, "again"),
          issueTool(
            "split_issue",
            {
              issueId: "${read.issue.issueId}",
              version: "${again.issue.version}",
              title: ISSUE_SPLIT_TITLE,
            },
            "child",
          ),
          {
            do: "text",
            chunks: [
              "Issue tools: ",
              ...["mine", "read", "plan", "moved", "again", "child"].map(
                (name) => `\n${name}=\${${name}}`,
              ),
            ],
          },
          { do: "end" },
        ],
      })
      const { turn } = await sendAndSettle(
        client,
        leadId,
        "Work the issue through tools",
        seen,
        abort,
      )
      const said = parseTagged(turnText(turn), "Issue tools: ")
      assert.ok(said, "lead turn did not report tool outputs")
      const plan = said.plan as { entryId?: string; issueId?: string } | undefined
      assert.match(plan?.entryId ?? "", /^ent_[0-9a-f]{32}$/)
      assert.equal(plan?.issueId, created.issueId)
      const again = said.again as { issue?: { status?: string } } | undefined
      assert.equal(again?.issue?.status, "review")

      const readBack = await client.calls.issues.get({ issue: created.issueId })
      assert.equal(readBack.issue.status, "review")
      assert.equal(readBack.issue.childCount, 1)
      const planned = readBack.entries.find((each) => each.entryId === plan?.entryId)
      assert.equal(planned?.intent, "plan")
      assert.equal(planned?.body, ISSUE_PLAN)
      assert.equal(planned?.author.kind, "thread")
      assert.equal(planned?.author.id, leadId)

      const listed = await everyIssue(client, "default")
      const children = listed.filter((each) => each.parentId === created.issueId)
      assert.equal(children.length, 1)
      assert.equal(children[0]?.title, ISSUE_SPLIT_TITLE)
      assert.ok(
        readBack.entries.some(
          (each) =>
            each.event?.change === "subIssueOpened" &&
            each.event.childId === children[0]?.issueId,
        ),
        "parent timeline has no subIssueOpened for split child",
      )
    })
  },
)
