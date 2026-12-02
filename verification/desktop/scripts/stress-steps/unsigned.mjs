import { CannotRun } from "../lib/cli.mjs"
import { MODELS } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { composerControls, css } from "../lib/selectors.mjs"
import { join } from "node:path"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { rmSync, writeFileSync } from "node:fs"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  composerSaysNothing,
  dock,
  otherAgent,
  pickModel,
  prompt,
  send,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "unsigned",
  default: 1,
  what: "conversations switched from the composer's picker to the other agent while it answers its opening as not signed in: the send is refused, the picker says the agent isn't signed in (the composer says nothing), no switch is recorded, and the next message runs on the agent it was on",
  shuffled: 220,
  rank: 2,
}

/**
 * A conversation switched to the other agent from the composer's picker,
 * as a person does: the pick is only staged (taken back once, then picked
 * again), and the next message sent makes the switch. Then forked from
 * its row's More menu. Each is talked
 * to after: the first turn of each new session is the one given the
 * earlier turns (`SAYS.carried`), and it runs on the agent and model
 * asked for. The window draws a line at the switch, and the fork opens
 * on the copied turns and a line after them.
 */
/**
 * A switch to an agent that is not signed in where the conversation runs:
 * the harness answers its session/new with "authentication required"
 * (`--refusals`), as Codex on a VM with no saved login does. The send is
 * refused before anything reaches either agent, the picker says why in
 * words (not a bare model_change_not_applied) and the composer nothing, the picker goes back to the
 * conversation's own model, no switch is recorded, and the next message
 * runs on the agent it was on.
 */
export default async function unsignedStep(run, step, failures) {
  try {
    await unsignedSwitch(run, step, failures)
  } finally {
    // The steps after read the main conversation in the window.
    await openStressConversation(run.page, run.main.id, run.main.title)
  }
}

async function unsignedSwitch(run, step, failures) {
  const other = otherAgent(run.stack.agent)
  const target = catalog.models.find((model) => model.modelId === MODELS[other])
  if (!target) throw new CannotRun(`the catalog has no ${MODELS[other]}`)
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, " unsigned")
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
  if (failures.length || !before) return
  await openStressConversation(
    run.page,
    conversationId,
    await titleOf(run, conversationId),
  )
  const picker = dock(run.page).locator(css.modelChip)
  const own = catalog.models.find((model) => model.modelId === before.model)
  if (!own) throw new CannotRun(`the catalog has no ${before.model}`)
  const refusal = join(run.stack.refusals, `${other}.session-new`)
  writeFileSync(refusal, "")
  try {
    await pickModel(run.page, picker, target)
    const refused = prompt(run, STRESS.reply, step, " refused switch")
    await send(run, conversationId, refused, failures)
    const pickerSays = () =>
      dock(run.page)
        .locator(composerControls.pickerNote)
        .getAttribute("data-tooltip")
        .then((text) => text ?? "")
        .catch(() => "")
    const said = await waitFor(
      async () => (await pickerSays()).includes(composerControls.signInRequired),
      30_000,
    )
    await composerSaysNothing(run.page, "of the refused switch", failures)
    if (run.evidence)
      await dock(run.page)
        .locator(".desktop-composer")
        .screenshot({ path: join(run.evidence, `unsigned-${run.engine}.png`) })
        .catch(() => {})
    if (!said) {
      failures.push(
        `the picker did not say the agent isn't signed in: ${JSON.stringify(await pickerSays())}`,
      )
    }
    if (run.evidence)
      await run.page.screenshot({
        path: join(run.evidence, `unsigned-${run.engine}.png`),
        scale: "css",
      })
    if (
      !(await waitFor(
        async () => (await picker.getAttribute("aria-label"))?.includes(own.displayName),
        5_000,
      ))
    )
      failures.push("the picker did not go back to the conversation's own model")
    const view = await run.client.conversation.read(conversationId)
    if (view.model !== before.model || view.handoffs.length)
      failures.push("a switch the agent could not open was recorded")
    if (view.messages.some((each) => each.userText === refused))
      failures.push("the message sent with the refused switch reached an agent")
  } finally {
    rmSync(refusal, { force: true })
  }
  const after = prompt(run, STRESS.reply, step, " after refused switch")
  const seen = await send(run, conversationId, after, failures)
  const { turn } = await settled(run, conversationId, seen, after, "completed", failures)
  if (turn && turn.model && turn.model !== before.model)
    failures.push(`the next message ran on ${turn.model}, not ${before.model}`)
}
