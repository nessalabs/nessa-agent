import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import {
  PARK_IDLE_SECONDS,
  expectShown,
  prompt,
  send,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"
import { followedOnce } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "parks",
  default: 1,
  what: "conversations left idle until the gateway parks their agent, then talked to again",
  shuffled: 180,
}

/**
 * park: another conversation is left idle, unwatched, until the
 * gateway parks its agent (its lease ends `idle`); it is opened
 * in the window and the message sent there starts the agent
 * again on its provider session
 */
export default async function parkStep(run, step, failures) {
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, " park")
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, first),
  )
  const { view: before } = await settled(
    run,
    conversationId,
    new Set(),
    first,
    "completed",
    failures,
  )
  if (failures.length) return
  // Nothing reads it meanwhile: a read opens its agent, a follower keeps it.
  await sleep((PARK_IDLE_SECONDS + 4) * 1000)
  const parked = await followedOnce(run, conversationId)
  const lease = parked.lease
  if (lease?.state !== "ended" || lease?.cause !== "idle") {
    failures.push(
      `the idle conversation was not parked: its lease is ${lease?.state ?? "missing"}${
        lease?.cause ? ` (${lease.cause})` : ""
      }`,
    )
    return
  }
  // A person opens the parked conversation and writes in it: the window
  // shows it with no agent running, and Send starts one.
  await openStressConversation(
    run.page,
    conversationId,
    await titleOf(run, conversationId),
  )
  const second = prompt(run, STRESS.reply, step, " after parking")
  const seen = await send(
    run,
    conversationId,
    second,
    failures,
    new Set(before.messages.map((each) => each.executionId)),
  )
  const { view: after } = await settled(
    run,
    conversationId,
    seen,
    second,
    "completed",
    failures,
  )
  await expectShown(run.page, `${SAYS.echo}${second}`, failures)
  if (after?.lease?.state !== "live")
    failures.push(`the next message left the lease ${after?.lease?.state ?? "missing"}`)
  else if (!(after.lease.revision > (before.lease?.revision ?? 0)))
    failures.push("the next message ran on the parked agent's lease, not a new one")
  await openStressConversation(run.page, run.main.id, run.main.title)
}
