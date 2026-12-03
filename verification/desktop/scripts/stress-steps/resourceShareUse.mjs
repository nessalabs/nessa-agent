import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { as, groupWithPeople, refusal } from "../lib/stress-groups.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "resourceShareUses",
  default: 1,
  what: "a chat shared to comment takes the person's comment and keeps it from the agent, and refuses their send; shared to use, the person drives the chat when its agent runs on an API key (and is refused on a subscription), their turn is saved as theirs, and a stopped share or a passed end time refuses their next send",
  after: 311,
}

/**
 * resourceShareUse: the first person makes a chat of their own and talks in
 * it. Shared with the second person to comment, the second person's comment
 * is saved and not handed to the agent (`recorded`, never `pending`), and
 * their send is refused. Shared to use: on an agent that runs on an API key
 * (the stress gateway's Claude does), the second person's message is
 * answered and saved under the share; on one that runs on a subscription
 * (Codex), it is refused. Stopped, their next send is refused. Shared to use
 * again with an end a few seconds out, a send after the end is refused.
 */
export default async function resourceShareUseStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "ru")
  try {
    const [owner, sharee] = group.people
    const conversationId = randomUUID()
    await owner.client.conversation.create({ conversationId, agent: run.stack.agent })
    const opening = prompt(run, STRESS.reply, step, " share-use opening")
    await owner.client.conversation.submit(
      owner.client.conversation.prepare(conversationId, opening),
    )
    const { view } = await settled(
      as(run, owner),
      conversationId,
      new Set(),
      opening,
      "completed",
      failures,
    )
    if (failures.length) return
    const seen = new Set(view?.messages.map((each) => each.executionId) ?? [])
    const resource = { kind: "conversation", id: conversationId }
    const person = { kind: "person", id: sharee.principalId }
    const id = (name) => `${conversationId}-${name}`
    const sends = (text) =>
      refusal(
        sharee.client.conversation.submit(
          sharee.client.conversation.prepare(conversationId, text),
        ),
      )

    await owner.client.shares.grant({
      requestId: id("comment"),
      resource,
      subject: person,
      access: "comment",
    })
    const comment = await sharee.client.conversation.message(
      conversationId,
      `a comment from the person it is shared with s${run.knobs.seed}`,
      "next_turn",
      { requestId: id("comment-note") },
    )
    if (comment.deliveryState !== "recorded")
      failures.push(
        `a comment through a comment share was ${comment.deliveryState}, not recorded: it reaches the agent`,
      )
    const commented = await sends(
      prompt(run, STRESS.reply, step, " share-use comment send"),
    )
    if (commented === "allowed")
      failures.push("a person a chat was shared with to comment sent in it")
    await owner.client.shares.revoke({
      requestId: id("comment-stop"),
      resource,
      subject: person,
    })

    const used = await owner.client.shares.grant({
      requestId: id("use"),
      resource,
      subject: person,
      access: "use",
    })
    const driving = prompt(run, STRESS.reply, step, " share-use drive")
    const drove = await sends(driving)
    if (run.stack.agent === "codex") {
      if (drove !== "forbidden")
        failures.push(
          `driving a chat whose agent runs on a subscription: ${drove}, not forbidden`,
        )
    } else if (drove !== "allowed") {
      failures.push(`driving a chat shared to use on an API key: ${drove}`)
    } else {
      await settled(as(run, sharee), conversationId, seen, driving, "completed", failures)
      const owned = await owner.client.conversation.read(conversationId)
      if (!owned.messages.some((each) => each.userText === driving))
        failures.push(
          "the owner does not see the turn the person a chat is shared with sent",
        )
    }

    await owner.client.shares.revoke({
      requestId: id("use-stop"),
      resource,
      subject: person,
      expectedRevision: used.revision,
    })
    const stopped = await sends(prompt(run, STRESS.reply, step, " share-use stopped"))
    if (stopped === "allowed") failures.push("a stopped use share still sent in the chat")

    const ends = Date.now() + 4_000
    await owner.client.shares.grant({
      requestId: id("use-ends"),
      resource,
      subject: person,
      access: "use",
      endsAtMs: ends,
    })
    const ended = await waitFor(async () => Date.now() > ends + 250, 15_000)
    if (!ended) failures.push("the use share's end time never passed")
    const late = await sends(prompt(run, STRESS.reply, step, " share-use ended"))
    if (late === "allowed")
      failures.push("a use share sent in the chat after its end time")
    await owner.client.shares.revoke({
      requestId: id("use-ends-stop"),
      resource,
      subject: person,
    })
  } finally {
    await group.close()
  }
}
