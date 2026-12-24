import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { refusalCode } from "../group-turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const EXPIRY_LEAD_MS = 4_000
const EXPIRY_WAIT_MS = 15_000

export default story(
  {
    rule: "SHARE-002",
    scenario: "reads-while-it-lasts",
    needs: ["world.local", "people.many", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
        sharer: person(),
        reader: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    const admin = await people.owner.client()
    const sharer = await people.sharer.client()
    const reader = await people.reader.client()

    const listedGroups = await admin.calls.organization.listGroups()
    const root = listedGroups.groups.find((each) => each.parentId === null)
    assert.ok(root, "the organization has a root group")
    const group = await admin.calls.organization.createGroup({
      revision: listedGroups.revision,
      parentId: root.id,
      name: `rs-${seed}`,
    })
    assert.ok(people.sharer.membershipId, "sharer has a membership id")
    assert.ok(people.reader.membershipId, "reader has a membership id")
    const addedSharer = await admin.calls.organization.addGroupMember({
      revision: group.revision,
      groupId: group.groupId,
      membershipId: people.sharer.membershipId,
    })
    await admin.calls.organization.addGroupMember({
      revision: addedSharer.revision,
      groupId: group.groupId,
      membershipId: people.reader.membershipId,
    })
    const groupOwner = { kind: "group" as const, id: group.groupId }

    const conversationId = randomUUID()
    await newChat(sharer, { conversationId, agent: agents.codex.kind })
    const resource = { kind: "conversation" as const, id: conversationId }
    const readerSubject = { kind: "person" as const, id: people.reader.principalId }
    const reads = () => refusalCode(reader.calls.sessions.get({ conversationId }))
    const reqId = (name: string) => `${conversationId}-${name}`

    assert.notEqual(
      await reads(),
      "allowed",
      "a chat nobody shared is not read by someone else",
    )

    const granted = await sharer.calls.sharing.setShare(
      { resource, subject: readerSubject, access: "read" },
      { requestId: reqId("person") },
    )
    assert.equal(granted.applied, true, "sharing with a person is applied")
    assert.equal(typeof granted.revision, "number", "sharing returns a revision")

    const retried = await sharer.calls.sharing.setShare(
      { resource, subject: readerSubject, access: "read" },
      { requestId: reqId("person") },
    )
    assert.equal(
      retried.revision,
      granted.revision,
      "a retried share answers the same revision",
    )

    assert.equal(await reads(), "allowed", "reading a chat shared to read succeeds")

    const received = await reader.calls.sharing.listReceivedShares()
    assert.ok(
      received.shares.some((each) => each.resource.id === conversationId),
      "share.received lists the chat shared with the person",
    )

    const listed = await sharer.calls.sharing.listShares({ resource })
    assert.equal(listed.shares.length, 1, "share.list returns one share")
    assert.equal(listed.shares[0]?.access, "read", "share.list reports read access")

    const sent = await refusalCode(
      sendText(reader, conversationId, "a reader may not send"),
    )
    assert.notEqual(sent, "allowed", "a reader may not send in a chat shared to read")

    const reshared = await refusalCode(
      reader.calls.sharing.setShare(
        {
          resource,
          subject: { kind: "person", id: people.sharer.principalId },
          access: "read",
        },
        { requestId: reqId("reshare") },
      ),
    )
    assert.equal(
      reshared,
      "share_not_found",
      "sharing someone else's chat is refused share_not_found",
    )

    await sharer.calls.sharing.revokeShare(
      { resource, subject: readerSubject, expectedRevision: granted.revision },
      { requestId: reqId("person-stop") },
    )
    assert.notEqual(await reads(), "allowed", "a stopped share no longer reads the chat")

    const endsAtMs = world.clock.wallNow() + EXPIRY_LEAD_MS
    await sharer.calls.sharing.setShare(
      { resource, subject: groupOwner, access: "read", endsAtMs },
      { requestId: reqId("team") },
    )
    assert.equal(await reads(), "allowed", "reading a chat shared with the team succeeds")

    const { revision } = await admin.calls.organization.listGroups()
    const kept = await refusalCode(
      admin.calls.organization.deleteGroup({ revision, groupId: group.groupId }),
    )
    assert.equal(
      kept,
      "group_has_shares",
      "deleting a team named by a share is refused group_has_shares",
    )

    await waitFor(
      reads,
      (status) => status !== "allowed",
      AbortSignal.any([abort, AbortSignal.timeout(EXPIRY_WAIT_MS)]),
      "the team share to stop reading after its end time passes",
    )

    await sharer.calls.sharing.revokeShare(
      { resource, subject: groupOwner },
      { requestId: reqId("team-stop") },
    )
    assert.equal(
      (await sharer.calls.sharing.listShares({ resource })).shares.length,
      0,
      "the chat lists no shares after both are stopped",
    )
  },
)
