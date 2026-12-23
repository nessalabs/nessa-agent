import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import {
  ISSUE_UPDATE,
  ISSUE_UPDATE_BYTES,
  issueTool,
  parseTagged,
  sendAndSettle,
  turnText,
  waitForBrief,
  wholeBody,
} from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"

const DESCRIPTION_BYTES = 4096
const CUT_DESCRIPTION_BYTES = 2048
const CUT_BODY_BYTES = 1024
const ELLIPSIS_BYTES = Buffer.byteLength("…")

const holds = (value: unknown, wanted: string): boolean =>
  value === wanted ||
  (value !== null &&
    typeof value === "object" &&
    Object.values(value).some((each) => holds(each, wanted)))

export default story(
  {
    rule: "ILEAD-002",
    scenario: "largest-update-is-answered-as-taken",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    await asOwner(people, async (client) => {
      const head = "Done when the largest update reads back whole. "
      const description = head + "d".repeat(DESCRIPTION_BYTES - head.length)
      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Largest update through issue tools",
          description,
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      const leadId = created.lead?.threadId
      assert.ok(leadId, "created issue has no lead thread")
      const briefView = await waitForBrief(client, leadId, created, abort)
      const seen = new Set(briefView.messages.map((each) => each.executionId))

      await agent.queueTurn({
        steps: [
          issueTool("read_issue", { issueId: created.issueId }, "read"),
          issueTool(
            "post_to_issue",
            { issueId: created.issueId, body: ISSUE_UPDATE, intent: "update" },
            "big",
          ),
          issueTool("read_issue", { issueId: created.issueId }, "again"),
          issueTool("read_text", { issueId: created.issueId }, "text"),
          {
            do: "text",
            chunks: [
              "Issue big: ",
              ...["read", "big", "again", "text"].map((name) => `\n${name}=\${${name}}`),
            ],
          },
          { do: "end" },
        ],
      })
      const { turn } = await sendAndSettle(
        client,
        leadId,
        "Post the 16 KiB update and read it back",
        seen,
        abort,
      )
      const said = parseTagged(turnText(turn), "Issue big: ")
      assert.ok(said, "lead turn did not report tool outputs")
      const read = (
        said.read as { issue?: { description?: string; descriptionBytes?: number } }
      )?.issue
      assert.equal(read?.descriptionBytes, DESCRIPTION_BYTES)
      assert.ok(
        Buffer.byteLength(read?.description ?? "") <=
          CUT_DESCRIPTION_BYTES + ELLIPSIS_BYTES,
      )
      assert.ok(description.startsWith((read?.description ?? "").replace(/…$/, "")))
      const big = said.big as { entryId?: string; issueId?: string } | undefined
      assert.match(big?.entryId ?? "", /^ent_[0-9a-f]{32}$/)
      assert.equal(big?.issueId, created.issueId)
      const againEntries =
        (
          said.again as {
            entries?: { entryId?: string; body?: string; bodyBytes?: number }[]
          }
        )?.entries ?? []
      const bigShown = againEntries.find((each) => each.entryId === big?.entryId)
      assert.equal(bigShown?.bodyBytes, ISSUE_UPDATE_BYTES)
      assert.ok(
        Buffer.byteLength(bigShown?.body ?? "") <= CUT_BODY_BYTES + ELLIPSIS_BYTES,
      )
      assert.ok(
        holds(said.text, description),
        "read_text did not answer the whole description",
      )

      const after = await client.calls.issues.get({ issue: created.issueId })
      const updated = after.entries.find((each) => each.entryId === big?.entryId)
      assert.ok(updated, "posted update missing from issue.read")
      assert.equal(updated.intent, "update")
      assert.equal(await wholeBody(client, created.issueId, updated), ISSUE_UPDATE)
    })
  },
)
