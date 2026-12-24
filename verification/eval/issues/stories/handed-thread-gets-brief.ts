import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { sendAndSettle, waitForBrief } from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ILEAD-001",
    scenario: "handed-thread-gets-its-brief",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    await asOwner(people, async (client) => {
      const threadId = randomUUID()
      await newChat(client, { conversationId: threadId, agent: LEAD_AGENT })
      await sendAndSettle(
        client,
        threadId,
        "Existing thread ready for hand-off",
        new Set(),
        abort,
      )
      const beforeTitle = (await client.calls.sessions.list()).conversations.find(
        (each) => each.conversationId === threadId,
      )?.title
      assert.ok(beforeTitle, "existing thread has no title before hand-off")
      const opened = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Handed to existing thread",
        })
      ).issue
      const handed = (
        await client.calls.issues.setLead({
          issue: opened.issueId,
          version: opened.version,
          threadId,
        })
      ).issue
      assert.equal(handed.lead?.threadId, threadId)
      await waitForBrief(client, threadId, handed, abort)
      const afterTitle = (await client.calls.sessions.list()).conversations.find(
        (each) => each.conversationId === threadId,
      )?.title
      assert.equal(
        afterTitle,
        beforeTitle,
        "handing an issue to an existing thread must not rename it",
      )
    })
  },
)
