import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { as, groupWithPeople } from "../lib/stress-groups.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "groupAsks",
  needs: ["modelProvider"],
  default: 1,
  what: "an agent in a group's conversation asks a decision: it is for the person who started the turn, whose list row carries it, and not for the other person in the group, who cannot pause it and whose own message leaves it waiting; a page-by-page catalogue walk reaches the group's conversation; a question in a person's own chat stays theirs when the chat is given to the group",
  after: 310,
}

/**
 * groupAsk: the second person's turn in a group conversation asks its
 * owner one decision (`ask_owner`). The ask names the second person, their
 * list row carries it and their decisions list it; the first person, in the
 * same group and listing the same conversation, sees no ask on it and no
 * decision, cannot pause its auto-pick, and their own next message does
 * not answer it. Walking the catalogue with conversation.observe goes on
 * from the person's own chats into the group's and reaches it.
 */
export default async function groupAskStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "ga")
  try {
    const [first, second] = group.people
    const channel = await group.channel(first, "ask")
    const conversationId = randomUUID()
    await first.client.conversation.create({
      conversationId,
      agent: run.stack.agent,
      channelId: channel.channelId,
    })
    await group.bind(first, conversationId)
    const asking = prompt(run, STRESS.ask, step, " group")
    await second.client.conversation.submit(
      second.client.conversation.prepare(conversationId, asking),
    )
    const { view } = await settled(
      as(run, second),
      conversationId,
      new Set(),
      asking,
      "completed",
      failures,
    )
    if (failures.length) return
    const rowAsk = async (person) => {
      const { conversations } = await person.client.conversation.list({})
      return conversations.find((each) => each.conversationId === conversationId)
    }
    const asked = await waitFor(async () => (await rowAsk(second))?.ask, 15_000)
    if (!asked) {
      failures.push("the person whose turn asked does not see the ask on their row")
      return
    }
    if (asked.askedOf !== second.principalId)
      failures.push(`the ask is for ${asked.askedOf}, not the person whose turn asked it`)
    if (!(await walked(second.client)).has(conversationId))
      failures.push(
        "walking the catalogue page by page leaves out the group's conversation",
      )
    const firstRow = await rowAsk(first)
    if (!firstRow)
      failures.push("the other person in the group does not list the conversation")
    else if (firstRow.ask)
      failures.push("the other person in the group is shown the ask too")
    const theirs = await second.client.conversation.decisions(conversationId)
    const others = await first.client.conversation.decisions(conversationId)
    if (!theirs.decisions?.some((each) => each.ask.askId === asked.askId))
      failures.push("the asker's decisions do not list the ask")
    if (others.decisions?.length)
      failures.push("the other person in the group lists the asker's decision")
    if (await first.client.conversation.pauseAutoPick(conversationId, asked.askId, true))
      failures.push("the other person in the group paused the asker's auto-pick")
    const aside = prompt(run, STRESS.reply, step, " group aside")
    await first.client.conversation.submit(
      first.client.conversation.prepare(conversationId, aside),
    )
    await settled(
      as(run, first),
      conversationId,
      new Set(view?.messages.map((each) => each.executionId) ?? []),
      aside,
      "completed",
      failures,
    )
    const still = (await rowAsk(second))?.ask
    if (still?.askId !== asked.askId)
      failures.push("the other person's message answered the asker's decision")

    // A question asked in the second person's own chat stays theirs when
    // they give that chat to the group.
    const own = randomUUID()
    await second.client.conversation.create({
      conversationId: own,
      agent: run.stack.agent,
    })
    const ownAsking = prompt(run, STRESS.ask, step, " own")
    await second.client.conversation.submit(
      second.client.conversation.prepare(own, ownAsking),
    )
    await settled(as(run, second), own, new Set(), ownAsking, "completed", failures)
    const rowOf = async (person, id) =>
      (await person.client.conversation.list({})).conversations.find(
        (each) => each.conversationId === id,
      )
    const ownAsk = await waitFor(async () => (await rowOf(second, own))?.ask, 15_000)
    if (!ownAsk) {
      failures.push("a question in the person's own chat is not on their row")
      return
    }
    await second.client.channels.transfer({
      requestId: `${own}-to-group`,
      conversationId: own,
      to: group.owner,
    })
    if ((await rowOf(second, own))?.ask?.askId !== ownAsk.askId)
      failures.push(
        "a question stopped being the asker's when their chat moved to the group",
      )
    if ((await second.client.conversation.decisions(own)).decisions?.length !== 1)
      failures.push("the asker does not list their decision after the chat moved")
    const seen = await rowOf(first, own)
    if (!seen) failures.push("the other person does not list the chat given to the group")
    else if (seen.ask)
      failures.push("the other person is shown the moved chat's question")
  } finally {
    await group.close()
  }
}

/** Every conversation id a `conversation.observe` walk returns, to its end. */
async function walked(client) {
  const ids = new Set()
  let cursor
  for (let page = 0; page < 50; page += 1) {
    const observed = await client.conversation.observe(
      cursor === undefined ? {} : { cursor },
    )
    for (const row of observed.conversations) ids.add(row.conversationId)
    if (observed.complete || !observed.cursor) break
    cursor = observed.cursor
  }
  return ids
}
