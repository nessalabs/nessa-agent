import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import { ended, prompt, settled, untilView } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "withdrawals",
  default: 1,
  what: "conversations whose agent asks for a review that is withdrawn and answered at the same moment: the turn ends, and the next two messages are taken at once and complete",
  shuffled: 240,
}

/**
 * A review withdrawn and answered at the same moment, as the chaos check
 * does: one of the two wins and the turn ends. The next message is taken at
 * once, never refused as closed until a retry opens the conversation. Under
 * this race an agent can stop itself and wait for its owner's close; the
 * close that the next message makes must then confirm (#1720,
 * docs/state/services/sdk/cleanup-proof.md).
 */
export default async function withdrawStep(run, step, failures) {
  const conversationId = randomUUID()
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  run.checked.push(conversationId)
  const asks = prompt(run, STRESS.permission, step, " withdrawn")
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, asks),
  )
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
  const deny = asking.permissions[0].options.find((each) => each.effect === "deny")
  await Promise.allSettled([
    run.client.conversation.cancel(target, "withdrawn by the stress check"),
    run.client.conversation.answer(target, deny.id),
  ])
  const { view: withdrawn } = await untilView(run, conversationId, (view) =>
    view.messages.some((turn) => turn.userText === asks && ended(turn)),
  )
  if (!withdrawn?.messages.some((turn) => turn.userText === asks && ended(turn))) {
    failures.push("the turn whose review was withdrawn did not end")
    return
  }
  for (const round of [1, 2]) {
    const next = prompt(run, STRESS.reply, step, ` after withdrawal ${round}`)
    const refused = await run.client.conversation
      .submit(run.client.conversation.prepare(conversationId, next))
      .then(
        () => null,
        (error) => error.code ?? error.message,
      )
    if (refused) {
      failures.push(`a message after a withdrawn review was refused: ${refused}`)
      return
    }
    await settled(run, conversationId, new Set(), next, "completed", failures)
    if (failures.length) return
  }
}
