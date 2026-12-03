import { as, groupWithPeople, refusal } from "../lib/stress-groups.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "groupDeletes",
  default: 1,
  what: "a group that owns a channel is not deleted (group_owns_resources); once the channel is given to a person in it, the delete goes through, and a transfer to a group the person is not in is refused",
  after: 310,
}

/**
 * groupDelete: a person makes a channel the group owns. Deleting the group
 * is refused group_owns_resources. Giving the channel to the owner, a
 * person they are not, is refused. Giving it to themselves moves it: their
 * channel list shows it as theirs, and the group, owning nothing now, is
 * deleted.
 */
export default async function groupDeleteStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "gd")
  try {
    const [first] = group.people
    const channel = await group.channel(first, "delete")
    let { revision } = await group.admin.groups.list()
    const refused = await refusal(group.admin.groups.delete(revision, group.groupId))
    if (refused !== "group_owns_resources")
      failures.push(
        `deleting a group that owns a channel: ${refused}, not group_owns_resources`,
      )

    const { principalId: ownerId } = await group.admin.auth.session()
    const away = await refusal(
      first.client.channels.transfer({
        requestId: `${channel.channelId}-away`,
        channelId: channel.channelId,
        to: { kind: "person", id: ownerId },
      }),
    )
    if (away !== "forbidden")
      failures.push(`giving a channel to someone else: ${away}, not forbidden`)

    const moved = await as(run, first).client.channels.transfer({
      requestId: `${channel.channelId}-mine`,
      channelId: channel.channelId,
      to: { kind: "person", id: first.principalId },
    })
    if (moved.from.kind !== "group" || moved.to.id !== first.principalId)
      failures.push(`the transfer answered ${JSON.stringify(moved)}`)
    revision = (await group.admin.groups.list()).revision
    const deleted = await refusal(group.admin.groups.delete(revision, group.groupId))
    if (deleted !== "allowed")
      failures.push(`deleting a group that owns nothing: ${deleted}`)
  } finally {
    await group.close()
  }
}
