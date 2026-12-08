import assert from "node:assert/strict"
import { gateway, mock, nessaClient, person, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"
import { teamChannel, teamWithAda } from "../team-work.ts"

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
    const { groupId } = await teamWithAda(owner, people.ada.membershipId)
    const made = await teamChannel(ada, agents.codex, groupId, `within-${seed}`)
    const { principalId: ownerId } = await owner.auth.session()
    assert.equal(
      await refused(
        ada.channels.transfer({
          requestId: `away-${seed}`,
          channelId: made.channelId,
          to: { kind: "person", id: ownerId },
        }),
        channelRefusal,
      ),
      "forbidden",
    )
    const still = (await ada.channels.list()).channels.find(
      (channel) => channel.channelId === made.channelId,
    )
    assert.deepEqual(still?.owner, { kind: "group", id: groupId })
  },
)
