import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { groupWithPeople, refusal } from "../lib/stress-groups.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "resourceShares",
  needs: ["modelProvider"],
  default: 1,
  what: "a person shares their own chat: the person it is shared with reads it and nothing more, sees it in what is shared with them, and loses it when the share is stopped; a team share reaches its members until its end time passes; a team a share names is not deleted (group_has_shares); and only the owner shares",
  after: 310,
}

/**
 * resourceShare: the first person makes a chat of their own. The second
 * person cannot read it. Shared with the second person to read, they read
 * it, find it in share.received, and are refused a send and a share of
 * their own. Stopped, the read is refused again. Shared with the team they
 * are both in, with an end a few seconds out, the second person reads it
 * until the end passes. While the team share is held, deleting the team is
 * refused group_has_shares; once stopped, `close()` deletes it.
 */
export default async function resourceShareStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "rs")
  try {
    const [owner, reader] = group.people
    const conversationId = randomUUID()
    await owner.client.conversation.create({ conversationId, agent: run.stack.agent })
    const resource = { kind: "conversation", id: conversationId }
    const person = { kind: "person", id: reader.principalId }
    const reads = () => refusal(reader.client.conversation.read(conversationId))
    const id = (name) => `${conversationId}-${name}`

    const before = await reads()
    if (before === "allowed")
      failures.push("a chat nobody shared was read by someone else")

    const granted = await owner.client.shares.grant({
      requestId: id("person"),
      resource,
      subject: person,
      access: "read",
    })
    if (!granted.applied || typeof granted.revision !== "number")
      failures.push(`sharing with a person answered ${JSON.stringify(granted)}`)
    const retried = await owner.client.shares.grant({
      requestId: id("person"),
      resource,
      subject: person,
      access: "read",
    })
    if (retried.revision !== granted.revision)
      failures.push("a retried share answered a different revision")
    const shared = await reads()
    if (shared !== "allowed") failures.push(`reading a chat shared to read: ${shared}`)
    const received = await reader.client.shares.received()
    if (!received.shares.some((each) => each.resource.id === conversationId))
      failures.push("share.received does not list the chat shared with the person")
    const listed = await owner.client.shares.list(resource)
    if (listed.shares.length !== 1 || listed.shares[0].access !== "read")
      failures.push(`share.list answered ${JSON.stringify(listed)}`)
    const sent = await refusal(
      reader.client.conversation.submit(
        reader.client.conversation.prepare(conversationId, "a reader may not send"),
      ),
    )
    if (sent === "allowed")
      failures.push("a person a chat was shared with to read sent in it")
    const reshared = await refusal(
      reader.client.shares.grant({
        requestId: id("reshare"),
        resource,
        subject: { kind: "person", id: owner.principalId },
        access: "read",
      }),
    )
    if (reshared !== "share_not_found")
      failures.push(`sharing someone else's chat: ${reshared}, not share_not_found`)

    await owner.client.shares.revoke({
      requestId: id("person-stop"),
      resource,
      subject: person,
      expectedRevision: granted.revision,
    })
    const stopped = await reads()
    if (stopped === "allowed") failures.push("a stopped share still reads the chat")

    const ends = Date.now() + 4_000
    await owner.client.shares.grant({
      requestId: id("team"),
      resource,
      subject: group.owner,
      access: "read",
      endsAtMs: ends,
    })
    const team = await reads()
    if (team !== "allowed") failures.push(`reading a chat shared with the team: ${team}`)
    const { revision } = await group.admin.groups.list()
    const kept = await refusal(group.admin.groups.delete(revision, group.groupId))
    if (kept !== "group_has_shares")
      failures.push(`deleting a team a share names: ${kept}, not group_has_shares`)
    const ended = await waitFor(
      async () => Date.now() > ends && (await reads()) !== "allowed",
      15_000,
    )
    if (!ended) failures.push("a team share still reads the chat after its end time")
    await owner.client.shares.revoke({
      requestId: id("team-stop"),
      resource,
      subject: group.owner,
    })
    if ((await owner.client.shares.list(resource)).shares.length !== 0)
      failures.push("the chat still lists a share after both were stopped")
  } finally {
    await group.close()
  }
}
