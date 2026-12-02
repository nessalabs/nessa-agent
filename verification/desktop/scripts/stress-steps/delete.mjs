import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { choose, prompt, sessionRow, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "deletes",
  default: 1,
  what: "conversations deleted from a row's More menu, once asked",
  shuffled: 240,
}

/**
 * delete: another conversation is deleted from its row's More menu,
 * once asked; the gateway refuses it as deleted, and neither
 * list nor the window holds it
 */
export default async function deleteStep(run, step, failures) {
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, " delete")
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, first),
  )
  await settled(run, conversationId, new Set(), first, "completed", failures)
  if (failures.length) return
  await choose(run.page, conversationId, "Delete…")
  const asked = run.page.locator("[data-delete-session]")
  await asked.waitFor({ timeout: 10_000 })
  // Marked as the delete is confirmed, and no sooner: from here a
  // follower's stream of it ending is the delete's, and before it any
  // failure of that stream is a failure.
  run.deleted.add(conversationId)
  await asked.locator('[data-delete-action="confirm"]').click({ timeout: 10_000 })
  const gone = await waitFor(async () => {
    try {
      await run.client.conversation.read(conversationId)
      return false
    } catch (error) {
      return error?.code === "conversation_deleted"
    }
  }, 60_000)
  if (!gone) failures.push("the gateway still reads the deleted conversation")
  const { conversations } = await run.client.conversation.list({})
  if (conversations.some((each) => each.conversationId === conversationId))
    failures.push("the gateway's list still holds the deleted conversation")
  const hidden = await waitFor(
    async () => (await sessionRow(run.page, conversationId).count()) === 0,
    15_000,
  )
  if (!hidden) failures.push("the window still lists the deleted conversation")
}
