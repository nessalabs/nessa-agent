import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { expectShown, prompt, send, settled, titleOf } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "asides",
  default: 2,
  what: "other conversations opened and talked to in the window between rounds",
  shuffled: 160,
}

/**
 * aside: another conversation is opened in the window and talked to
 */
export default async function asideStep(run, step, failures) {
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, " aside")
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, first),
  )
  await settled(run, conversationId, new Set(), first, "completed", failures)
  const title = await titleOf(run, conversationId)
  await openStressConversation(run.page, conversationId, title)
  const second = prompt(run, STRESS.reply, step, " aside again")
  const seen = await send(run, conversationId, second, failures)
  await settled(run, conversationId, seen, second, "completed", failures)
  await expectShown(run.page, `${SAYS.echo}${second}`, failures)
  await openStressConversation(run.page, run.main.id, run.main.title)
}
