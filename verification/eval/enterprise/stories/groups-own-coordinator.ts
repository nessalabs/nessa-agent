import assert from "node:assert/strict"
import { gateway, mock, nessaClient, person, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"
import { teamWith } from "../team-work.ts"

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
    const { channelRefusal, groupRefusal } = await nessaClient()
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const { groupId } = await teamWith(owner, people.ada.membershipId)
    const team = { kind: "group" as const, id: groupId }
    const own = (await ada.channels.list()).channels.find(
      (channel) => channel.channelId === "default",
    )
    const coordinator = own?.coordinatorConversationId
    assert.ok(coordinator, "ada's Conversations channel names a coordinator")
    await ada.conversation.create({
      conversationId: coordinator,
      agent: agents.codex.kind,
    })
    const loose = await ada.conversation.create({ agent: agents.codex.kind })
    const move = (
      conversationId: string,
      to: typeof team | { kind: "person"; id: string },
      tag: string,
    ) => ada.channels.transfer({ requestId: `${tag}-${seed}`, conversationId, to })
    assert.equal(
      await refused(move(coordinator, team, "coordinator"), channelRefusal),
      "invalid_request",
    )
    const given = await move(loose.conversationId, team, "loose")
    assert.deepEqual(
      given.to,
      team,
      "an ordinary conversation of ada's moves the same way",
    )
    assert.equal(
      await refused(
        owner.groups.delete((await owner.groups.list()).revision, groupId),
        groupRefusal,
      ),
      "group_owns_resources",
    )
    await move(
      loose.conversationId,
      { kind: "person", id: people.ada.principalId },
      "back",
    )
    await owner.groups.delete((await owner.groups.list()).revision, groupId)
    assert.ok(
      !(await owner.groups.list()).groups.some((group) => group.id === groupId),
      "with the ordinary conversation back, the team owns nothing: the coordinator never moved",
    )
  },
)
