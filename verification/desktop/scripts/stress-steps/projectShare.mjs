import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import { as, groupWithPeople } from "../lib/stress-groups.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "projectShares",
  default: 1,
  what: "a person's project with two chats in it: the person it is shared with lists none of its chats through share.chats until something is shared, only the one chat shared with them, both once the project is shared, none again once both shares stop, and none for a project that is not there",
  after: 310,
}

const sorted = (ids) => [...ids].sort()
const same = (left, right) =>
  JSON.stringify(sorted(left)) === JSON.stringify(sorted(right))

/**
 * projectShare: the first person makes a project of their own and talks in
 * two chats in it. The second person asks share.chats for that project at
 * each step: with nothing shared, with one chat shared, with the project
 * shared, after both shares stop, and for a project id nobody has.
 */
export default async function projectShareStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "ps")
  try {
    const [owner, reader] = group.people
    const tag = randomUUID()
    const model = (await readWithReviews(run.client, run.main.id)).runtime?.model
    const project = await owner.client.channels.create({
      requestId: `${tag}-project`,
      name: `stress project share ${step.index} s${run.knobs.seed}`,
      agent: run.stack.agent,
      model,
      coordinator: false,
    })
    const chats = []
    for (const name of ["first", "second"]) {
      const conversationId = randomUUID()
      await owner.client.conversation.create({
        conversationId,
        agent: run.stack.agent,
        channelId: project.channelId,
      })
      const opening = prompt(run, STRESS.reply, step, ` project share ${name}`)
      await owner.client.conversation.submit(
        owner.client.conversation.prepare(conversationId, opening),
      )
      await settled(
        as(run, owner),
        conversationId,
        new Set(),
        opening,
        "completed",
        failures,
      )
      if (failures.length) return
      chats.push(conversationId)
    }
    const person = { kind: "person", id: reader.principalId }
    const listed = async () =>
      (await reader.client.shares.chats(project.channelId)).chats.map(
        (chat) => chat.conversationId,
      )
    const expect = async (want, why) => {
      const seen = await listed()
      if (!same(seen, want))
        failures.push(
          `${why}: share.chats listed ${JSON.stringify(seen)}, not ${JSON.stringify(want)}`,
        )
    }

    const own = await owner.client.shares.chats(project.channelId)
    if (
      !same(
        own.chats.map((chat) => chat.conversationId),
        chats,
      ) ||
      !own.complete
    )
      failures.push(`the owner's share.chats answered ${JSON.stringify(own)}`)
    await expect([], "nothing is shared")

    const chatShare = { kind: "conversation", id: chats[0] }
    await owner.client.shares.grant({
      requestId: `${tag}-chat`,
      resource: chatShare,
      subject: person,
      access: "read",
    })
    await expect([chats[0]], "one chat of the project is shared")

    const projectShare = { kind: "channel", id: project.channelId }
    await owner.client.shares.grant({
      requestId: `${tag}-channel`,
      resource: projectShare,
      subject: person,
      access: "read",
    })
    await expect(chats, "the project is shared")
    const page = await reader.client.shares.chats(project.channelId)
    if (page.chats.some((chat) => chat.channelId !== project.channelId))
      failures.push("share.chats answered a row outside the project")

    await owner.client.shares.revoke({
      requestId: `${tag}-stop-channel`,
      resource: projectShare,
      subject: person,
    })
    await owner.client.shares.revoke({
      requestId: `${tag}-stop-chat`,
      resource: chatShare,
      subject: person,
    })
    await expect([], "both shares stopped")

    const nowhere = await reader.client.shares.chats("ch_aaaaaaaaaa")
    if (nowhere.chats.length !== 0 || !nowhere.complete)
      failures.push(`a project nobody has answered ${JSON.stringify(nowhere)}`)
  } finally {
    await group.close()
  }
}
