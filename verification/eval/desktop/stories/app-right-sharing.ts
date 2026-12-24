import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { person, story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"

export default story(
  {
    rule: "APPRIGHT-016",
    scenario: "plugin-shares-persons-chat",
    needs: ["world.local", "people.many", "agent.mock"],
    world: {
      ...appWorld(),
      people: { owner: person({ role: "owner" }), reader: person() },
    },
  },
  async ({ world, people }) => {
    const owner = await people.owner.app()
    const mate = await people.reader.client()
    const { app: own } = await installedApp(world, owner, "own", ["sharing.change"])
    const { app: reader } = await installedApp(world, owner, "reader", [
      "sharing.read.everywhere",
    ])
    const { app: sharer, principal } = await installedApp(world, owner, "sharer", [
      "sharing.change.everywhere",
    ])
    try {
      const id = randomUUID()
      await owner.sessions.create({ conversationId: id, agent: AGENT })
      const resource = { kind: "conversation" as const, id }
      const subject = { kind: "person" as const, id: people.reader.principalId }
      const grant = () => ({
        resource,
        subject,
        access: "read" as const,
      })

      assert.equal(await refusal(reader.sharing.setShare(grant())), "forbidden")
      assert.equal(await refusal(own.sharing.setShare(grant())), "share_not_found")
      assert.equal(await refusal(own.sharing.getShareCandidates()), "forbidden")
      const { people: found } = await sharer.sharing.getShareCandidates()
      assert.ok(found.some((each) => each.principalId === people.reader.principalId))
      assert.equal(found.find((each) => each.you)?.principalId, people.owner.principalId)
      assert.equal(
        await refusal(
          sharer.sharing.setShare({
            ...grant(),
            subject: { kind: "person", id: principal },
          }),
        ),
        "share_subject_not_found",
        "a plugin is nobody to share with",
      )

      await sharer.sharing.setShare(grant())
      assert.equal((await mate.sessions.get({ conversationId: id })).conversationId, id)
      const { shares } = await reader.sharing.listShares({ resource })
      assert.deepEqual(
        shares.map((share) => [share.subject.id, share.sharedBy]),
        [[people.reader.principalId, principal]],
      )
      await sharer.sharing.revokeShare({ resource, subject })
      assert.ok(
        await refusal(mate.sessions.get({ conversationId: id })),
        "the shared chat is gone",
      )

      const [everyone] = (await mate.sharing.getShareCandidates()).teams
      assert.ok(everyone, "the organization's own team")
      const theirs = randomUUID()
      await mate.sessions.create({ conversationId: theirs, agent: AGENT })
      await mate.sharing.setShare({
        resource: { kind: "conversation", id: theirs },
        subject: { kind: "group", id: everyone.id },
        access: "read",
      })
      const received = await reader.sharing.listReceivedShares()
      assert.deepEqual(
        received.shares.map((share) => share.resource.id),
        [theirs],
        "what others share with the plugin's person",
      )
    } finally {
      own.close()
      reader.close()
      sharer.close()
    }
  },
)
