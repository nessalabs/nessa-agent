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
      await owner.conversation.create({ conversationId: id, agent: AGENT })
      const resource = { kind: "conversation" as const, id }
      const subject = { kind: "person" as const, id: people.reader.principalId }
      const grant = () => ({
        requestId: randomUUID(),
        resource,
        subject,
        access: "read" as const,
      })

      assert.equal(await refusal(reader.shares.grant(grant())), "forbidden")
      assert.equal(await refusal(own.shares.grant(grant())), "share_not_found")
      assert.equal(await refusal(own.shares.candidates()), "forbidden")
      const { people: found } = await sharer.shares.candidates()
      assert.ok(found.some((each) => each.principalId === people.reader.principalId))
      assert.equal(found.find((each) => each.you)?.principalId, people.owner.principalId)
      assert.equal(
        await refusal(
          sharer.shares.grant({ ...grant(), subject: { kind: "person", id: principal } }),
        ),
        "share_subject_not_found",
        "a plugin is nobody to share with",
      )

      await sharer.shares.grant(grant())
      assert.equal((await mate.conversation.read(id)).conversationId, id)
      const { shares } = await reader.shares.list(resource)
      assert.deepEqual(
        shares.map((share) => [share.subject.id, share.sharedBy]),
        [[people.reader.principalId, principal]],
      )
      await sharer.shares.revoke({ requestId: randomUUID(), resource, subject })
      assert.ok(await refusal(mate.conversation.read(id)), "the shared chat is gone")

      const [everyone] = (await mate.shares.candidates()).teams
      assert.ok(everyone, "the organization's own team")
      const theirs = randomUUID()
      await mate.conversation.create({ conversationId: theirs, agent: AGENT })
      await mate.shares.grant({
        requestId: randomUUID(),
        resource: { kind: "conversation", id: theirs },
        subject: { kind: "group", id: everyone.id },
        access: "read",
      })
      const received = await reader.shares.received()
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
