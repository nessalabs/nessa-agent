import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "./gateway-stack.mjs"

function samePeerKey(left, right) {
  return (
    left?.length === right?.length && left.every((byte, index) => byte === right[index])
  )
}

export function grantChat(follower, grantor, id, enrolled, options) {
  return grantChats(follower, grantor, [id], enrolled, options)
}

export async function grantChats(
  follower,
  grantor,
  ids,
  enrolled,
  { afterEnrollment, waitMs = 45_000 } = {},
) {
  const created = await grantor.client.pairing.create({ enrollee: "gateway" })
  const joined = await follower.peer.enroll({
    address: grantor.address,
    code: created.code,
    ...(grantor.relay ? { relay: grantor.relay } : {}),
  })
  enrolled.peerKey = joined.peerKey
  await afterEnrollment?.()
  let claimed
  for (let tries = 0; tries < 40 && !claimed; tries += 1) {
    claimed = (await grantor.client.pairing.status(created.status.invitationId))
      .claimedDeviceKey
    if (!claimed) await sleep(250)
  }
  if (!claimed) throw new Error("the follower never claimed the grantor's invitation")
  const approved = await grantor.client.pairing.approve(
    created.status.invitationId,
    claimed,
  )
  if (approved.activationStopped)
    throw new Error(`approving the follower stopped: ${approved.activationStopped}`)
  const peer = await waitFor(async () => {
    const found = (await follower.peer.list()).items.find((item) =>
      samePeerKey(item.peerKey, enrolled.peerKey),
    )
    return found?.phase === "active" && found.credentialId ? found : null
  }, waitMs)
  if (!peer?.credentialId) {
    const found = (await follower.peer.list()).items.find((item) =>
      samePeerKey(item.peerKey, enrolled.peerKey),
    )
    throw new Error(
      `the follower has no credential for the grantor (${found?.phase ?? "absent"})`,
    )
  }
  for (const id of ids)
    await grantor.client.conversation.share(id, peer.credentialId, ["read"])
  await follower.peer.follow({
    peerKey: peer.peerKey,
    conversations: ids,
    keepBytes: 268435456,
  })
  const listed = await waitFor(async () => {
    const { conversations } = await follower.conversation.list({})
    const held = new Set(conversations.map((row) => row.conversationId))
    return ids.every((id) => held.has(id))
  }, waitMs)
  if (!listed) {
    const current = (await follower.peer.list()).items.find((item) =>
      samePeerKey(item.peerKey, enrolled.peerKey),
    )
    throw new Error(
      `the granted chat never joined the follower's list (peer ${current?.phase ?? "absent"}, sync ${current?.sync?.state ?? "unknown"})`,
    )
  }
  return peer.credentialId
}
