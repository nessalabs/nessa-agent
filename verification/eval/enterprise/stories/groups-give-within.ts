import assert from "node:assert/strict"
import { gateway, mock, nessaClient, person, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"
import { teamChannel, teamWith } from "../team-work.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "GROUP-005",
    scenario: "given-only-within",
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
    const { groupId, rootId } = await teamWith(owner, people.ada.membershipId)
    const other = await owner.calls.organization.createGroup({
      revision: (await owner.calls.organization.listGroups()).revision,
      parentId: rootId,
      name: "other",
    })
    const made = await teamChannel(ada, agents.codex, groupId, `within-${seed}`)
    const { principalId: ownerId } = await owner.calls.connection.get()
    const moveTo = (to: { kind: "person" | "group"; id: string }, tag: string) =>
      ada.calls.organization.setOwner(
        { channelId: made.channelId, to },
        { requestId: `${tag}-${seed}` },
      )
    assert.equal(
      await refused(moveTo({ kind: "person", id: ownerId }, "person"), channelRefusal),
      "forbidden",
    )
    assert.equal(
      await refused(
        moveTo({ kind: "group", id: other.groupId }, "group"),
        channelRefusal,
      ),
      "forbidden",
    )
    const still = (await everyProject(ada)).channels.find(
      (channel) => channel.channelId === made.channelId,
    )
    assert.deepEqual(still?.owner, { kind: "group", id: groupId })
    const adaId = people.ada.principalId
    const mine = await moveTo({ kind: "person", id: adaId }, "mine")
    assert.deepEqual(mine.to, { kind: "person", id: adaId })
  },
)
