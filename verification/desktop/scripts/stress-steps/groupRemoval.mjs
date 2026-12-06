import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { as, groupWithPeople, refusal } from "../lib/stress-groups.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "groupRemovals",
  needs: ["modelProvider"],
  default: 1,
  what: "a person taken out of a group loses its work at once: the list they follow drops the group's conversation on its next page, the view they follow ends, and what they send next is refused, while the person still in the group goes on",
  after: 310,
}

/**
 * groupRemoval: the second person follows the conversation list and the
 * group conversation's view while the first talks in it. The owner takes
 * the second person out of the group. The first person's next message
 * moves the conversation: the second person's next list page leaves it
 * out, their view ends, and a message they send is refused. The first
 * person's turn is answered as before.
 */
export default async function groupRemovalStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "gr")
  const following = []
  try {
    const [first, second] = group.people
    const channel = await group.channel(first, "removal")
    const conversationId = randomUUID()
    await first.client.conversation.create({
      conversationId,
      agent: run.stack.agent,
      channelId: channel.channelId,
    })
    await group.bind(first, conversationId)
    const opening = prompt(run, STRESS.reply, step, " removal first")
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

    let lastList = null
    let viewEnded = null
    following.push(
      await second.client.subscriptions.list({
        list: (list) => {
          lastList = list
        },
        ended: () => {},
      }),
    )
    following.push(
      await second.client.subscriptions.view(conversationId, {
        view: () => {},
        ended: (end) => {
          viewEnded = end
        },
      }),
    )
    const listed = await waitFor(
      async () =>
        lastList?.conversations.some((each) => each.conversationId === conversationId),
      15_000,
    )
    if (!listed)
      failures.push("the second person's list never showed the group's conversation")

    const { revision } = await group.admin.groups.list()
    await group.admin.groups.removeMember(revision, group.groupId, second.membershipId)
    const later = prompt(run, STRESS.reply, step, " removal after")
    await first.client.conversation.submit(
      first.client.conversation.prepare(conversationId, later),
    )
    await settled(
      as(run, first),
      conversationId,
      new Set(view?.messages.map((each) => each.executionId) ?? []),
      later,
      "completed",
      failures,
    )
    const dropped = await waitFor(
      async () =>
        lastList &&
        !lastList.conversations.some((each) => each.conversationId === conversationId),
      15_000,
    )
    if (!dropped)
      failures.push(
        "the list of a person taken out of the group still shows its conversation",
      )
    if (!(await waitFor(async () => viewEnded, 15_000)))
      failures.push("the view of a person taken out of the group did not end")
    const sent = await refusal(
      second.client.conversation.submit(
        second.client.conversation.prepare(
          conversationId,
          prompt(run, STRESS.reply, step, " removal refused"),
        ),
      ),
    )
    if (sent === "allowed")
      failures.push(
        "a person taken out of the group still sent a message in its conversation",
      )
  } finally {
    for (const each of following) await each.close().catch(() => {})
    await group.close()
  }
}
