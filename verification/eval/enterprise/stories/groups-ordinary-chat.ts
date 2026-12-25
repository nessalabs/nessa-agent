import assert from "node:assert/strict"
import { gateway, mock, nessaClient, person, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"
import { teamWith } from "../team-work.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "GROUP-005",
    scenario: "ordinary-chat-given-and-back",
    needs: ["world.local"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }), ada: person() },
      agents: { codex: mock.codex() },
    },
  },
  async ({ people, agents, seed }) => {
    const { groupRefusal } = await nessaClient()
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const { groupId } = await teamWith(owner, people.ada.membershipId)
    const team = { kind: "group" as const, id: groupId }
    const loose = await newChat(ada, { agent: agents.codex.kind })
    const move = (to: typeof team | { kind: "person"; id: string }, tag: string) =>
      ada.organization.setOwner(
        { sessionId: loose.sessionId, to },
        { requestId: `${tag}-${seed}` },
      )
    const given = await move(team, "loose")
    assert.deepEqual(given.to, team, "ada's chat is the team's")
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
    await move({ kind: "person", id: people.ada.principalId }, "back")
    await owner.organization.deleteGroup({
      ifRevision: (await owner.organization.listGroups()).revision,
      groupId,
    })
    assert.ok(
      !(await owner.organization.listGroups()).items.some(
        (group) => group.groupId === groupId,
      ),
      "with the chat back, the team owns nothing",
    )
  },
)
