import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { sendAndSettle, waitForBrief } from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"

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
      await client.conversation.create({ conversationId: threadId, agent: LEAD_AGENT })
      await sendAndSettle(
        client,
        threadId,
        "Existing thread ready for hand-off",
        new Set(),
        abort,
      )
      const beforeTitle = (await client.conversation.list({})).conversations.find(
        (each) => each.conversationId === threadId,
      )?.title
      assert.ok(beforeTitle, "existing thread has no title before hand-off")
      const opened = await client.issues.create({
        projectId: "default",
        title: "Handed to existing thread",
      })
      const handed = await client.issues.handOff({
        issue: opened.issueId,
        version: opened.version,
        threadId,
      })
      assert.equal(handed.lead?.threadId, threadId)
      await waitForBrief(client, threadId, handed, abort)
      const afterTitle = (await client.conversation.list({})).conversations.find(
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
