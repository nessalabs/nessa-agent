import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import {
  ended,
  prompt,
  send,
  settled,
  titleOf,
  untilView,
} from "../lib/stress-shared.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "withdrawals",
  default: 1,
  what: "conversations whose agent asks for a review that is withdrawn: the turn ends, and the next two messages sent in the window are taken at once and complete",
  after: 340,
}

/**
 * A review withdrawn while the agent waits on it, as the chaos check does.
 * The turn ends, and the next message sent in the window is taken at once,
 * never refused as closed until a retry opens the conversation. When a
 * withdrawal races an answer the agent can stop itself and wait for its
 * owner's close; the close that the next message makes must then confirm
 * (#1720, docs/state/services/sdk/cleanup-proof.md).
 */
export default async function withdrawStep(run, step, failures) {
  try {
    await withdrawAndSend(run, step, failures)
  } finally {
    await openStressConversation(run.page, run.main.id, run.main.title)
  }
}

async function withdrawAndSend(run, step, failures) {
  const conversationId = randomUUID()
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  run.checked.push(conversationId)
  const first = prompt(run, STRESS.reply, step, " before withdrawal")
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, first),
  )
  await settled(run, conversationId, new Set(), first, "completed", failures)
  if (failures.length) return
  await openStressConversation(
    run.page,
    conversationId,
    await titleOf(run, conversationId),
  )
  const asks = prompt(run, STRESS.permission, step, " withdrawn")
  await send(run, conversationId, asks, failures)
  const { view: asking } = await untilView(
    run,
    conversationId,
    (view) => view.permissions?.length > 0,
  )
  if (!asking?.permissions?.length) {
    failures.push("the agent asked for no review to withdraw")
    return
  }
  const { permissionTargets } = await import("@nessa/client")
  const [target] = permissionTargets(asking)
  await run.client.conversation.cancel(target, "withdrawn by the stress check")
  const { view: withdrawn } = await untilView(run, conversationId, (view) =>
    view.messages.some((turn) => turn.userText === asks && ended(turn)),
  )
  if (!withdrawn?.messages.some((turn) => turn.userText === asks && ended(turn))) {
    failures.push("the turn whose review was withdrawn did not end")
    return
  }
  for (const round of [1, 2]) {
    const next = prompt(run, STRESS.reply, step, ` after withdrawal ${round}`)
    const before = await send(run, conversationId, next, failures)
    await settled(run, conversationId, before, next, "completed", failures)
    if (failures.length) return
    const drawn = await run.page.locator('[data-role="user"]', { hasText: next }).count()
    if (drawn !== 1)
      failures.push(`message ${round} after a withdrawn review is drawn ${drawn} times`)
  }
}
