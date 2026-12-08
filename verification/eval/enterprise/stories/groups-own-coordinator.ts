import assert from "node:assert/strict"
import { gateway, mock, nessaClient, person, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"
import { teamWithAda } from "../team-work.ts"

export default story(
  {
    rule: "GROUP-005",
    scenario: "own-coordinator-kept",
    needs: ["world.local"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }), ada: person() },
      agents: { codex: mock.codex() },
    },
  },
  async ({ people, agents, seed }) => {
    const { channelRefusal } = await nessaClient()
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const { groupId } = await teamWithAda(owner, people.ada.membershipId)
    const own = (await ada.channels.list()).channels.find(
      (channel) => channel.channelId === "default",
    )
    const coordinator = own?.coordinatorConversationId
    assert.ok(coordinator, "ada's Conversations channel names a coordinator")
    await ada.conversation.create({
      conversationId: coordinator,
      agent: agents.codex.kind,
    })
    assert.equal(
      await refused(
        ada.channels.transfer({
          requestId: `coordinator-${seed}`,
          conversationId: coordinator,
          to: { kind: "group", id: groupId },
        }),
        channelRefusal,
      ),
      "invalid_request",
    )
    const after = (await ada.channels.list()).channels.find(
      (channel) => channel.channelId === "default",
    )
    assert.equal(after?.coordinatorConversationId, coordinator)
    assert.deepEqual(after?.owner, { kind: "person", id: people.ada.principalId })
  },
)
