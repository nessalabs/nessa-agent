import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import { as, groupWithPeople } from "../lib/stress-groups.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "groupChannels",
  default: 1,
  what: "a channel a group owns, used by two people in the group: one makes it and a conversation in it, the other lists both and talks in the same conversation; the owner, who is not in the group, sees neither",
  after: 310,
}

/**
 * groupChannel: two people in a group, each on their own client. The first
 * makes a channel the group owns and a conversation in it, and the agent
 * answers them. The second lists the channel and the conversation and sends
 * their own message in it, which the agent answers too. The owner, in the
 * root group only, lists neither.
 */
export default async function groupChannelStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "gc")
  try {
    const [first, second] = group.people
    const channel = await group.channel(first, "shared")
    if (channel.owner?.kind !== undefined && channel.owner.kind !== "group")
      failures.push("the channel made for the group is not the group's")
    const conversationId = randomUUID()
    await first.client.conversation.create({
      conversationId,
      agent: run.stack.agent,
      channelId: channel.channelId,
    })
    const opening = prompt(run, STRESS.reply, step, " group first")
    await first.client.conversation.submit(
      first.client.conversation.prepare(conversationId, opening),
    )
    const { view } = await settled(
      as(run, first),
      conversationId,
      new Set(),
      opening,
      "completed",
      failures,
    )
    if (failures.length) return

    const channels = await second.client.channels.list()
    if (!channels.channels.some((each) => each.channelId === channel.channelId))
      failures.push("the second person in the group does not list the group's channel")
    const listed = await second.client.conversation.list({})
    if (!listed.conversations.some((each) => each.conversationId === conversationId))
      failures.push(
        "the second person in the group does not list the group's conversation",
      )
    const reply = prompt(run, STRESS.reply, step, " group second")
    await second.client.conversation.submit(
      second.client.conversation.prepare(conversationId, reply),
    )
    await settled(
      as(run, second),
      conversationId,
      new Set(view?.messages.map((each) => each.executionId) ?? []),
      reply,
      "completed",
      failures,
    )

    const owners = await group.admin.conversation.list({})
    if (owners.conversations.some((each) => each.conversationId === conversationId))
      failures.push("the owner, who is not in the group, lists the group's conversation")
    const ownersChannels = await group.admin.channels.list()
    if (ownersChannels.channels.some((each) => each.channelId === channel.channelId))
      failures.push("the owner, who is not in the group, lists the group's channel")
  } finally {
    await group.close()
  }
}
