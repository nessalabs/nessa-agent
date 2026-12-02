import { CannotRun } from "../lib/cli.mjs"
import { MODELS } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { css } from "../lib/selectors.mjs"
import { join } from "node:path"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  choose,
  dock,
  expectShown,
  otherAgent,
  pickModel,
  prompt,
  send,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "handoffs",
  default: 1,
  what: "conversations switched to the other agent from the composer's picker (staged, taken back, picked again, made by the next send), then forked from a row's More menu, and forked again into one id by three racing requests (one fork made, its copied turns recorded once), each talked to after",
  shuffled: 210,
  rank: 2,
}

export default async function handoffStep(run, step, failures) {
  const other = otherAgent(run.stack.agent)
  const target = catalog.models.find((model) => model.modelId === MODELS[other])
  if (!target) throw new CannotRun(`the catalog has no ${MODELS[other]}`)
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, " handoff")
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
  // Picking another provider's model only stages it: nothing is switched,
  // and no line is drawn, until a message is sent. Picking the
  // conversation's own model again takes the pick back.
  const picker = dock(run.page).locator(css.modelChip)
  const own = catalog.models.find((model) => model.modelId === before.model)
  if (!own) throw new CannotRun(`the catalog has no ${before.model}`)
  const line = run.page.locator(`${css.handoffLine}[data-handoff="switch"]`)
  const unswitched = async (what) => {
    if (
      !(await waitFor(
        async () => (await picker.getAttribute("aria-label"))?.includes(what.displayName),
        5_000,
      ))
    )
      failures.push(`the picker did not show ${what.displayName} once picked`)
    const moved = await waitFor(async () => {
      const view = await run.client.conversation.read(conversationId)
      return view.model !== before.model || view.handoffs.length > 0
    }, 2_000)
    if (moved)
      failures.push(`picking ${what.displayName} switched the conversation before a send`)
    if (await line.count())
      failures.push(`picking ${what.displayName} drew a switch line before a send`)
  }
  await pickModel(run.page, picker, target)
  await unswitched(target)
  if (run.evidence)
    await run.page.screenshot({
      path: join(run.evidence, `handoff-${run.engine}-staged.png`),
      scale: "css",
    })
  await pickModel(run.page, picker, own)
  await unswitched(own)
  await pickModel(run.page, picker, target)
  await unswitched(target)
  if (failures.length) return
  const afterSwitch = prompt(run, STRESS.reply, step, " after switch")
  const seen = await send(
    run,
    conversationId,
    afterSwitch,
    failures,
    new Set(before.messages.map((each) => each.executionId)),
  )
  const switched = await waitFor(async () => {
    const view = await run.client.conversation.read(conversationId)
    return view.model === target.modelId &&
      view.handoffs.filter((each) => each.kind === "switch").length === 1 &&
      view.handoffs.some((each) => each.kind === "switch" && each.to?.agent === other)
      ? view
      : null
  }, 30_000)
  if (!switched) {
    failures.push(`sending did not switch the conversation to ${other} once`)
    return
  }
  if (
    !(await line
      .first()
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => false))
  )
    failures.push("the window drew no line where the conversation was switched")
  const { turn: switchedTurn } = await settled(
    run,
    conversationId,
    seen,
    afterSwitch,
    "completed",
    failures,
  )
  carriedBy(switchedTurn, target.modelId, "the switch", first, failures)
  if (!(await carriedShown(run.page, target.modelId, afterSwitch)))
    failures.push("the window does not show the reply after the switch")
  if (run.evidence)
    await run.page.screenshot({
      path: join(run.evidence, `handoff-${run.engine}-switch.png`),
      scale: "css",
    })
  // Forked from the row: the window opens the fork, on the copied turns.
  const listed = new Set(
    (await run.client.conversation.list({})).conversations.map(
      (each) => each.conversationId,
    ),
  )
  await choose(run.page, conversationId, "Fork")
  const forkId = await waitFor(async () => {
    const { conversations } = await run.client.conversation.list({})
    return conversations.find((each) => !listed.has(each.conversationId))?.conversationId
  }, 15_000)
  if (!forkId) {
    failures.push("the gateway never listed the fork")
    return
  }
  run.checked.push(forkId)
  const forked = await run.client.conversation.read(forkId)
  const copied = forked.handoffs.find((each) => each.kind === "fork")
  if (forked.model !== target.modelId)
    failures.push(`the fork runs ${forked.model}, not its source's ${target.modelId}`)
  if (!copied || (copied.turns?.length ?? 0) !== 2)
    failures.push(
      `the fork copied ${copied?.turns?.length ?? "no"} turns, not the source's 2`,
    )
  if (forked.messages.length > 0) failures.push("the fork said something of its own")
  if (
    !(await run.page
      .locator(`${css.handoffLine}[data-handoff="fork"]`)
      .first()
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => false))
  )
    failures.push("the window did not open the fork on its copied turns")
  await expectShown(run.page, `${SAYS.echo}${first}`, failures)
  const inFork = prompt(run, STRESS.reply, step, " in fork")
  const forkSeen = await send(run, forkId, inFork, failures, new Set())
  const { turn: forkTurn } = await settled(
    run,
    forkId,
    forkSeen,
    inFork,
    "completed",
    failures,
  )
  // Its own first turn ran on the same model and was given the copied turns.
  carriedBy(forkTurn, target.modelId, "the fork", first, failures)
  if (!(await carriedShown(run.page, target.modelId, inFork)))
    failures.push("the window does not show the fork's own reply after the copied one")
  if (run.evidence)
    await run.page.screenshot({
      path: join(run.evidence, `handoff-${run.engine}-fork.png`),
      scale: "css",
    })
  // Forks into one id raced from three requests: one request sent twice at
  // once, and another request. The id keeps one fork seed, so the retry is
  // the same fork (or told to wait while the first runs), and the other
  // request is refused; the fork records its copied turns once.
  const racedId = randomUUID()
  const racedRequest = randomUUID()
  const raced = await Promise.allSettled([
    run.client.conversation.fork(conversationId, {
      conversationId: racedId,
      requestId: racedRequest,
    }),
    run.client.conversation.fork(conversationId, {
      conversationId: racedId,
      requestId: racedRequest,
    }),
    run.client.conversation.fork(conversationId, {
      conversationId: racedId,
      requestId: randomUUID(),
    }),
  ])
  if (
    raced[2].status === "fulfilled" &&
    raced.slice(0, 2).some((each) => each.status === "fulfilled")
  )
    failures.push("two requests both made the raced fork")
  if (raced.every((each) => each.status === "rejected"))
    failures.push(
      `every raced fork was refused: ${raced.map((each) => each.reason?.message).join("; ")}`,
    )
  const madeIds = raced
    .filter((each) => each.status === "fulfilled")
    .map((each) => each.value.conversationId)
  if (madeIds.some((made) => made !== racedId))
    failures.push(`a raced fork request opened ${madeIds.join(", ")}, not ${racedId}`)
  // A retry turned away while the first ran is let in once it has ended.
  const again = await run.client.conversation
    .fork(conversationId, { conversationId: racedId, requestId: racedRequest })
    .then(
      (made) => made,
      (error) => error,
    )
  const owner = raced[2].status === "fulfilled" ? "other" : "first"
  if (owner === "first" && again instanceof Error)
    failures.push(
      `a retry of the raced fork was refused after it was made: ${again.message}`,
    )
  if (owner === "first" && !(again instanceof Error) && again.conversationId !== racedId)
    failures.push(
      `a retry of the raced fork opened ${again.conversationId}, not ${racedId}`,
    )
  // A fork from another request, once the id is made, is refused: the
  // made fork is never reopened as that request's own. This is the fork's
  // early check; the same rule under the creation gate, for a request that
  // passed that check before the fork was made, is a unit test's to race.
  // The read below then still finds the one fork, with its copy recorded once.
  const late = await run.client.conversation
    .fork(conversationId, { conversationId: racedId, requestId: randomUUID() })
    .then(
      (made) => made,
      (error) => error,
    )
  if (!(late instanceof Error))
    failures.push(
      `a later fork from another request opened the raced fork ${late.conversationId}`,
    )
  else if (late.code !== "submission_conflict")
    failures.push(
      `a later fork from another request was refused as ${late.code}, not submission_conflict`,
    )
  run.checked.push(racedId)
  const racedView = await run.client.conversation.read(racedId)
  const racedForks = racedView.handoffs.filter((each) => each.kind === "fork")
  if (racedForks.length !== 1 || (racedForks[0].turns?.length ?? 0) !== 2)
    failures.push(
      `the raced fork recorded ${racedForks.length} forks with ${racedForks[0]?.turns?.length ?? "no"} turns, not one with the source's 2`,
    )
  // The raced fork is a chat like any other: opened from its row and
  // talked to through the composer, its reply in the window and the view.
  await openStressConversation(run.page, racedId, racedView.title ?? "")
  if (
    !(await run.page
      .locator(`${css.handoffLine}[data-handoff="fork"]`)
      .first()
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => false))
  )
    failures.push("the window did not open the raced fork on its copied turns")
  const inRaced = prompt(run, STRESS.reply, step, " in raced fork")
  const racedSeen = await send(run, racedId, inRaced, failures, new Set())
  const { turn: racedTurn } = await settled(
    run,
    racedId,
    racedSeen,
    inRaced,
    "completed",
    failures,
  )
  carriedBy(racedTurn, target.modelId, "the raced fork", first, failures)
  if (!(await carriedShown(run.page, target.modelId, inRaced)))
    failures.push("the window does not show the raced fork's own reply")
  // The source is as it was.
  const source = await run.client.conversation.read(conversationId)
  if (source.messages.length !== 2)
    failures.push(`the fork changed its source: ${source.messages.length} turns`)
  await openStressConversation(run.page, run.main.id, run.main.title)
}

/**
 * Whether `turn`, the first after a handoff, was the one given the earlier
 * turns, on `model`: the scenario answers that turn alone with `SAYS.carried`
 * and the prompt it was given, which quotes `earlier`, a message said before.
 */
function carriedBy(turn, model, what, earlier, failures) {
  const said = (turn?.parts ?? [])
    .filter((part) => part.kind === "text")
    .map((part) => part.text)
    .join("")
  if (!said.startsWith(`${SAYS.carried}${model}: `))
    failures.push(
      `the first turn after ${what} said ${JSON.stringify(said.slice(0, 200))}, not that it carried the earlier turns on ${model}`,
    )
  else if (!said.includes(JSON.stringify(earlier)))
    failures.push(`the first turn after ${what} was not given ${JSON.stringify(earlier)}`)
}

/**
 * Whether the window shows, whole, the reply on `model` to `message`: it says
 * back the prompt it answered, which ends with `message`, so no other reply
 * quotes it, and it is shown whole once that end is.
 */
async function carriedShown(page, model, message) {
  return page
    .locator('.workspace-message[data-role="agent"]:visible')
    .filter({ hasText: `${SAYS.carried}${model}` })
    .filter({ hasText: message })
    .first()
    .waitFor({ timeout: 15_000 })
    .then(() => true)
    .catch(() => false)
}
