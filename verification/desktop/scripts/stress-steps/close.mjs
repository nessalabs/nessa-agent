import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  closeAcceptance,
  leaseReopenedAfter,
  parkingEvidence,
} from "../lib/stress-close.mjs"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { expectShown, prompt, send, settled, titleOf } from "../lib/stress-shared.mjs"
import { followedOnce } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "closes",
  default: 1,
  what: "conversations whose agent closes its own thread (close_thread) while the window shows it, parked once the turn ends, then talked to again",
  shuffled: 190,
}

/**
 * close: another conversation's agent closes its own thread
 * (close_thread) while the window shows it; once the turn ends
 * its agent is parked though followed (its lease ends `idle`),
 * a read then opens it, still closed, and it is parked again;
 * only the next message sent there starts it again
 */
export default async function closeStep(run, step, failures) {
  const conversationId = randomUUID()
  run.failureConversationId = conversationId
  const parkingOffset = run.stack.gateway.log().length
  const first = prompt(run, STRESS.reply, step, " close")
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  run.checked.push(conversationId)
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
  // The window shows it, so it is followed: an agent that closed its own
  // thread is parked anyway, unlike one that is only idle.
  await openStressConversation(
    run.page,
    conversationId,
    await titleOf(run, conversationId),
  )
  const closing = prompt(run, STRESS.close, step)
  const seen = await send(
    run,
    conversationId,
    closing,
    failures,
    new Set(before.messages.map((each) => each.executionId)),
  )
  const { view: closed } = await settled(
    run,
    conversationId,
    seen,
    closing,
    "completed",
    failures,
  )
  if (!closed) return
  let acceptance
  try {
    acceptance = closeAcceptance(
      readFileSync(run.acpRecording, "utf8"),
      closing,
      conversationId,
    )
  } catch {
    acceptance = { state: "invalid-recording", threadId: null, closing: null }
  }
  log(`close_thread acceptance ${JSON.stringify({ conversationId, ...acceptance })}`)
  if (acceptance.state !== "accepted") {
    failures.push(`close_thread did not accept this thread: ${acceptance.state}`)
    log(
      `close_thread parking ${JSON.stringify(parkingEvidence(run.stack.gateway.log(), parkingOffset, conversationId))}`,
    )
    return
  }
  await expectShown(run.page, SAYS.closed, failures)
  // The parking sweep looks at least every 15 s. The read that saw the
  // turn settle may have opened it again after a first park; the thread
  // is still closed, so that opening is parked too.
  const parked = await waitFor(async () => {
    const lease = (await followedOnce(run, conversationId)).lease
    return lease?.state === "ended" && lease?.cause === "idle" ? lease : null
  }, 45_000)
  log(
    `close_thread parking ${JSON.stringify({ conversationId, ...parkingEvidence(run.stack.gateway.log(), parkingOffset, conversationId) })}`,
  )
  if (!parked) {
    const lease = (await followedOnce(run, conversationId)).lease
    failures.push(
      `the closed thread's agent was not parked: its lease is ${lease?.state ?? "missing"}${
        lease?.cause ? ` (${lease.cause})` : ""
      }`,
    )
    return
  }
  // The gateway log carries what the conversation service said about this
  // thread. Those lines come from a crate split out of the gateway, and a
  // default log filter that named only the server crate dropped them all.
  const said = parkingEvidence(run.stack.gateway.log(), parkingOffset, conversationId)
  if (!said.accepted || said.targetParking === 0)
    failures.push(
      `the gateway log does not carry the conversation service's lines for this thread: ${JSON.stringify(said)}`,
    )
  // A read opens its agent, as a read does, and the thread is still
  // closed: that agent is parked again once idle, though the window
  // follows it. Only a message opens the thread.
  await run.client.conversation.read(conversationId)
  const again = await waitFor(async () => {
    const lease = (await followedOnce(run, conversationId)).lease
    return lease?.state === "ended" &&
      lease?.cause === "idle" &&
      lease.revision > parked.revision
      ? lease
      : null
  }, 45_000)
  log(
    `close_thread reopened-read parking ${JSON.stringify({ conversationId, ...parkingEvidence(run.stack.gateway.log(), parkingOffset, conversationId) })}`,
  )
  if (!again) {
    const lease = (await followedOnce(run, conversationId)).lease
    failures.push(
      `the closed thread a read opened was not parked again: its lease is ${
        lease?.state ?? "missing"
      }${lease?.cause ? ` (${lease.cause})` : ""}, revision ${lease?.revision} after ${
        parked.revision
      }`,
    )
    return
  }
  const next = prompt(run, STRESS.reply, step, " after close_thread")
  const after = await send(
    run,
    conversationId,
    next,
    failures,
    new Set(closed.messages.map((each) => each.executionId)),
  )
  const { view: reopened } = await settled(
    run,
    conversationId,
    after,
    next,
    "completed",
    failures,
  )
  await expectShown(run.page, `${SAYS.echo}${next}`, failures)
  if (reopened?.lease?.state !== "live")
    failures.push(
      `the message after close_thread left the lease ${reopened?.lease?.state ?? "missing"}`,
    )
  else if (!leaseReopenedAfter(reopened.lease, again))
    failures.push("the message after close_thread ran on the closed agent's lease")
  await openStressConversation(run.page, run.main.id, run.main.title)
}
