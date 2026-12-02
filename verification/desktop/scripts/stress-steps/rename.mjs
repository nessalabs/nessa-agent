import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  choose,
  prompt,
  send,
  sessionRow,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "renames",
  default: 1,
  what: "conversations renamed from a row's More menu, then talked to under the new title",
  shuffled: 200,
}

/**
 * rename: another conversation is renamed from its row's More menu;
 * the gateway's list and the window say the new title, and it
 * keeps it after a message sent there
 */
export default async function renameStep(run, step, failures) {
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, " rename")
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
  const renamed = `Renamed s${run.knobs.seed} ${step.index}`
  // As a person does: the row's More menu under the pointer, Rename, the
  // new title typed over the old one, and Return.
  await choose(run.page, conversationId, "Rename")
  const field = run.page.locator("[data-session-rename]")
  await field.fill(renamed)
  await field.press("Enter")
  const listed = await waitFor(async () => {
    const { conversations } = await run.client.conversation.list({})
    return (
      conversations.find((each) => each.conversationId === conversationId)?.title ===
      renamed
    )
  }, 15_000)
  if (!listed) failures.push("the gateway's list never said the new title")
  await rowShown(run.page, conversationId, renamed, failures)
  // A message after the rename keeps the person's title, not the first message's.
  await openStressConversation(run.page, conversationId, renamed)
  const second = prompt(run, STRESS.reply, step, " after rename")
  const seen = await send(
    run,
    conversationId,
    second,
    failures,
    new Set(before.messages.map((each) => each.executionId)),
  )
  await settled(run, conversationId, seen, second, "completed", failures)
  if ((await titleOf(run, conversationId)) !== renamed)
    failures.push("a message after the rename changed the title back")
  await openStressConversation(run.page, run.main.id, run.main.title)
}

/** Waits for `conversationId`'s row to say `title`. */
async function rowShown(page, conversationId, title, failures) {
  const shown = await sessionRow(page, conversationId)
    .filter({ has: page.getByText(title, { exact: true }) })
    .waitFor({ timeout: 15_000 })
    .then(() => true)
    .catch(() => false)
  if (!shown) failures.push(`the window never listed ${JSON.stringify(title)}`)
}
