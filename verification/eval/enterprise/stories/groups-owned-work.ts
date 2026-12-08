import assert from "node:assert/strict"
import { gateway, mock, nessaClient, person, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"
import { teamChannel, teamWithAda } from "../team-work.ts"

export default story(
  {
    rule: "GROUP-004",
    scenario: "owns-work-kept",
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
    const { before, groupId } = await teamWithAda(owner, people.ada.membershipId)
    const made = await teamChannel(ada, agents.codex, groupId, `owned-${seed}`)
    const owning = await owner.groups.list()
    assert.equal(
      await refused(owner.groups.delete(owning.revision, groupId), groupRefusal),
      "group_owns_resources",
    )
    const kept = await owner.groups.list()
    assert.equal(kept.revision, owning.revision, "a refused delete changes nothing")
    assert.ok(kept.groups.some((group) => group.id === groupId))
    const adaId = people.ada.principalId
    const taken = await ada.channels.transfer({
      requestId: `taken-${seed}`,
      channelId: made.channelId,
      to: { kind: "person", id: adaId },
    })
    assert.deepEqual(
      [taken.from, taken.to],
      [
        { kind: "group", id: groupId },
        { kind: "person", id: adaId },
      ],
    )
    const mine = (await ada.channels.list()).channels.find(
      (channel) => channel.channelId === made.channelId,
    )
    assert.deepEqual(mine?.owner, { kind: "person", id: adaId })
    await owner.groups.delete((await owner.groups.list()).revision, groupId)
    assert.deepEqual(
      (await owner.groups.list()).groups.map((group) => group.id).sort(),
      before.groups.map((group) => group.id).sort(),
    )
  },
)
