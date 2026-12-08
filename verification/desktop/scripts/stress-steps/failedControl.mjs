import { CannotRun } from "../lib/cli.mjs"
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
  ended,
  prompt,
  send,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"
import { stopShown } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "failedControls",
  default: 1,
  what: "conversations whose model is changed while a turn runs and the agent fails the change (ending the turn with it): the change settles and the turn ends without anyone asking, the composer says nothing is unconfirmed, and the next message completes",
  shuffled: 230,
  rank: 1,
}

/**
 * A model change the agent fails while a turn runs: the harness answers
 * its set_config_option with an internal error (`--refusals`), which ends
 * the agent's worker and the turn with it, as Claude's adapter did for a
 * real person. The change is settled without anyone asking again: nothing
 * stays pending, the composer says nothing of it, the turn is not
 * left at work with a Stop that stops nothing, and the next message
 * completes.
 */
export default async function failedControlStep(run, step, failures) {
  try {
    await failedModelControl(run, step, failures)
  } finally {
    // The steps after read the main conversation in the window.
    await openStressConversation(run.page, run.main.id, run.main.title)
  }
}

async function failedModelControl(run, step, failures) {
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, " control")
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
  const current = catalog.models.find((model) => model.modelId === before.runtime?.model)
  const target =
    current &&
    catalog.models.find(
      (model) => model.provider === current.provider && model.modelId !== current.modelId,
    )
  if (!target)
    throw new CannotRun("no second catalog model in this conversation's provider")
  await openStressConversation(
    run.page,
    conversationId,
    await titleOf(run, conversationId),
  )
  // Watched as a follower does, which opens and recovers nothing (a read
  // would: an opening read settles a pending change itself, and would
  // hide a gateway that never settles it on its own).
  // A follower subscribes again from its last cursor when its view ends
  // (the agent it followed was retired), as the product protocol says.
  let latest = null
  let cursor
  let following = null
  const follow = async () => {
    following = await run.client.subscriptions.view(
      conversationId,
      {
        view: (frame) => {
          latest = frame.view
          cursor = frame.cursor
        },
        ended: () => {
          following = null
        },
      },
      cursor ? { after: cursor } : {},
    )
  }
  await follow()
  const held = prompt(run, STRESS.pause, step, " control")
  await send(run, conversationId, held, failures)
  if (!(await stopShown(run.page)))
    failures.push("Send did not turn into Stop while the turn ran")
  const refusal = join(run.stack.refusals, `${run.stack.agent}.model`)
  writeFileSync(refusal, "")
  let answer
  try {
    answer = await run.client.conversation.setModel(conversationId, target.modelId).then(
      () => "applied",
      (error) => error.code ?? error.message,
    )
  } finally {
    rmSync(refusal, { force: true })
  }
  if (answer === "applied")
    failures.push("a model control the agent failed was answered as applied")
  const unsettled = (view) =>
    view.modelChange || view.messages.some((each) => !ended(each))
  const quiet = await waitFor(async () => {
    if (!following) await follow().catch(() => {})
    return latest && !unsettled(latest) ? latest : null
  }, 90_000).finally(() => following?.close())
  if (!quiet) {
    const view = latest ?? { messages: [] }
    failures.push(
      `after a failed model control the conversation stayed unsettled: ${JSON.stringify({
        modelChange: view.modelChange,
        turns: view.messages.map((each) => each.status),
      })}`,
    )
    return
  }
  await composerSaysNothing(run.page, "after a failed model control", failures)
  if (run.evidence)
    writeFileSync(
      join(run.evidence, `failed-control-${run.engine ?? "window"}-${step.index}.json`),
      JSON.stringify(
        { answer, before: current.modelId, after: quiet.runtime?.model },
        null,
        2,
      ),
    )
  const after = prompt(run, STRESS.reply, step, " after failed control")
  const seen = await send(run, conversationId, after, failures)
  await settled(run, conversationId, seen, after, "completed", failures)
  if (failures.length) return
  await stuckModelControl(run, step, conversationId, target, failures)
}

/**
 * The same failed control, but the agent cannot be opened again to settle
 * it either (its `session/resume` fails too), as a person's Boat chat was
 * left: the gateway holds the change unconfirmed, and only a send can
 * settle it. The window must not wait for a settle nobody asks for: the
 * composer says nothing, Send is offered, and once the agent can open
 * again the person's next message settles the change and completes.
 */
async function stuckModelControl(run, step, conversationId, target, failures) {
  const control = join(run.stack.refusals, `${run.stack.agent}.model`)
  const resume = join(run.stack.refusals, `${run.stack.agent}.session-resume`)
  const held = prompt(run, STRESS.pause, step, " stuck control")
  await send(run, conversationId, held, failures)
  if (!(await stopShown(run.page)))
    failures.push("Send did not turn into Stop while the turn ran")
  writeFileSync(control, "")
  writeFileSync(resume, "")
  try {
    const answer = await run.client.conversation
      .setModel(conversationId, target.modelId)
      .then(
        () => "applied",
        (error) => error.code ?? error.message,
      )
    rmSync(control, { force: true })
    if (answer === "applied")
      failures.push("a model control the agent failed was answered as applied")
    const stuck = await waitFor(async () => {
      const view = await run.client.conversation.read(conversationId).catch(() => null)
      return view?.modelChange?.status === "recovery_required" &&
        view.messages.every((each) => ended(each))
        ? view
        : null
    }, 60_000)
    if (!stuck) {
      failures.push("the change the agent could not settle was not left unconfirmed")
      return
    }
    const box = dock(run.page).locator("textarea")
    await box.fill(prompt(run, STRESS.reply, step, " while unconfirmed"))
    const offered = await waitFor(
      async () =>
        await dock(run.page)
          .getByRole(...composerControls.send)
          .isEnabled()
          .catch(() => false),
      10_000,
    )
    if (!offered)
      failures.push(
        "Send was held while the gateway waited for a send to settle the change",
      )
    await composerSaysNothing(run.page, "while the change was unconfirmed", failures)
    const warns = await dock(run.page)
      .locator(composerControls.pickerNote)
      .getAttribute("data-attention")
      .catch(() => null)
    if (warns !== "warning")
      failures.push("the picker did not mark the change it will check on the next send")
    if (run.evidence)
      await dock(run.page)
        .screenshot({ path: join(run.evidence, `stuck-control-${run.engine}.png`) })
        .catch(() => {})
    await box.fill("")
  } finally {
    rmSync(control, { force: true })
    rmSync(resume, { force: true })
  }
  const next = prompt(run, STRESS.reply, step, " after stuck control")
  // Read before Send: the picker shows the settled model once the send settles it.
  const shown = await dock(run.page)
    .locator(css.modelChip)
    .getAttribute("aria-label")
    .catch(() => null)
  const seen = await send(run, conversationId, next, failures)
  const { view, turn } = await settled(
    run,
    conversationId,
    seen,
    next,
    "completed",
    failures,
  )
  const ran = catalog.models.find((model) => model.modelId === turn?.model)
  if (ran && shown && !shown.includes(ran.displayName))
    failures.push(
      `the picker showed "${shown}" and the message ran on ${ran.displayName}`,
    )
  if (view?.modelChange)
    failures.push(
      `the send did not settle the unconfirmed change: ${JSON.stringify(view.modelChange)}`,
    )
  await composerSaysNothing(run.page, "after the send settled the change", failures)
}
