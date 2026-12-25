import assert from "node:assert/strict"
import { gateway, mock, nessaClient, person, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"
import { teamWith } from "../team-work.ts"
import { everyProject, newChat } from "../../src/client-steps.ts"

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
    const own = (await everyProject(ada)).channels.find(
      (channel) => channel.projectId === "default",
    )
    const coordinator = own?.coordinatorSessionId
    assert.ok(coordinator, "ada's Conversations channel names a coordinator")
    await newChat(ada, {
      sessionId: coordinator,
      agent: agents.codex.kind,
    })
    const loose = await newChat(ada, { agent: agents.codex.kind })
    const move = (
      conversationId: string,
      to: typeof team | { kind: "person"; id: string },
      tag: string,
    ) =>
      ada.organization.setOwner(
        { sessionId: conversationId, to },
        { requestId: `${tag}-${seed}` },
      )
    assert.equal(
      await refused(move(coordinator, team, "coordinator"), channelRefusal),
      "invalid_request",
    )
    const given = await move(loose.sessionId, team, "loose")
    assert.deepEqual(
      given.to,
      team,
      "an ordinary conversation of ada's moves the same way",
    )
    assert.equal(
      await refused(
        owner.organization.deleteGroup({
          ifRevision: (await owner.organization.listGroups()).revision,
          groupId,
        }),
        groupRefusal,
      ),
      "group_owns_resources",
    )
    await move(loose.sessionId, { kind: "person", id: people.ada.principalId }, "back")
    await owner.organization.deleteGroup({
      ifRevision: (await owner.organization.listGroups()).revision,
      groupId,
    })
    assert.ok(
      !(await owner.organization.listGroups()).items.some(
        (group) => group.groupId === groupId,
      ),
      "with the ordinary conversation back, the team owns nothing: the coordinator never moved",
    )
  },
)
