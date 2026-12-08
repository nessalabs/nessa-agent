import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { composerControls } from "../lib/selectors.mjs"
import {
  hasAgentSource,
  parentRestarted,
  parentStopCheckpoint,
} from "../lib/stress-parent-stop.mjs"
import { readFileSync } from "node:fs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  dock,
  ended,
  expectShown,
  prompt,
  seenTurns,
  send,
  settled,
  untilTurn,
} from "../lib/stress-shared.mjs"
import { sendShown, stopShown } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "parentstops",
  default: 1,
  what: "parent turns stopped in the window with running owned child and grandchild",
  shuffled: 20,
}

/**
 * parent-stop: Stop cancels the parent, owned child and grandchild without a report restart
 */
export default async function parentStopStep(run, step, failures) {
  const text = prompt(run, STRESS.parentStop, step)
  const seen = await send(run, run.main.id, text, failures)
  const owned = (turn) => {
    const said = (turn?.parts ?? []).map((part) => part.text ?? "").join("")
    const line = said.slice(said.indexOf(SAYS.owned) + SAYS.owned.length)
    return said.includes(SAYS.owned)
      ? line.match(/^([0-9a-f-]{36}) ([0-9a-f-]{36})/i)
      : null
  }
  const parent = await untilTurn(
    run,
    run.main.id,
    { text },
    (turn) => turn.status === "running" && owned(turn),
  )
  const childIds = owned(parent.turn)
  if (!childIds || parent.turn?.status !== "running") {
    failures.push("the parent did not identify its owned child seed")
    return
  }
  run.owned.add(childIds[1])
  const seedExecution = childIds[2]
  const seed = await untilTurn(
    run,
    childIds[1],
    0,
    (turn) => turn.executionId === seedExecution && turn.status === "completed",
  )
  if (
    !seed.turn ||
    !hasAgentSource(seed.turn, {
      conversationId: run.main.id,
      executionId: parent.turn.executionId,
    })
  ) {
    failures.push("the child seed lost its exact agent origin")
    return
  }
  const childText = prompt(run, STRESS.ownedChild, step)
  await run.client.conversation.submit(
    run.client.conversation.prepare(childIds[1], childText),
  )
  const child = await untilTurn(
    run,
    childIds[1],
    { text: childText },
    (turn) => turn.status === "running" && owned(turn),
  )
  const grandchildIds = owned(child.turn)
  if (
    !grandchildIds ||
    child.turn?.status !== "running" ||
    child.turn.agent !== undefined
  ) {
    failures.push("the child did not identify its running owned execution")
    return
  }
  childIds[2] = child.turn.executionId
  run.owned.add(grandchildIds[1])
  const grandchild = await untilTurn(
    run,
    grandchildIds[1],
    0,
    (turn) =>
      turn.executionId === grandchildIds[2] &&
      turn.status === "running" &&
      (turn.parts ?? []).some((part) => part.text?.includes(SAYS.waiting)),
  )
  if (!grandchild.turn || grandchild.turn.status !== "running") {
    failures.push("the grandchild never reached its running waiting turn")
    return
  }
  if (
    !hasAgentSource(grandchild.turn, {
      conversationId: childIds[1],
      executionId: child.turn.executionId,
    })
  ) {
    failures.push("the grandchild lost its exact child-turn author")
    return
  }
  await expectShown(run.page, SAYS.owned, failures)
  if (!(await stopShown(run.page))) {
    failures.push("the parent did not offer Stop while its descendants ran")
    return
  }
  const reportQueued = await waitFor(async () => {
    const view = await run.client.conversation.read(run.main.id)
    return view.messages.some(
      (turn) =>
        hasAgentSource(turn, {
          conversationId: childIds[1],
          executionId: seedExecution,
        }) && turn.status === "queued",
    )
  }, 30_000)
  if (!reportQueued) {
    failures.push("the child's completed seed report was not queued before parent Stop")
    return
  }
  const beforeStop = await seenTurns(run, run.main.id)
  const checkpoint = parentStopCheckpoint(readFileSync(run.acpRecording, "utf8"), text)
  await dock(run.page)
    .getByRole(...composerControls.stop)
    .click({ timeout: 10_000 })
  const stopped = await settled(run, run.main.id, seen, text, "cancelled", failures)
  if (stopped.turn?.executionId !== parent.turn.executionId)
    failures.push("Stop changed the selected parent execution identity")
  for (const [id, executionId] of [childIds.slice(1), grandchildIds.slice(1)]) {
    const final = await waitFor(async () => {
      const view = await run.client.conversation.read(id)
      const turn = view.messages.find((each) => each.executionId === executionId)
      return turn && ended(turn) ? turn : null
    }, 60_000)
    if (final?.status !== "cancelled")
      failures.push(`owned execution ${executionId} ended ${final?.status ?? "missing"}`)
  }
  // A terminal status alone can precede queue settlement. Require the full
  // current views to have no pending work or unanswered review/question.
  for (const id of [run.main.id, childIds[1], grandchildIds[1]]) {
    const idle = await waitFor(async () => {
      const view = await readWithReviews(run.client, id)
      return (
        view.queueComplete &&
        view.messages.every(ended) &&
        view.pending.length === 0 &&
        view.permissions.length === 0 &&
        view.questions.length === 0
      )
    }, 60_000)
    if (!idle) failures.push(`${id} did not settle after recursive Stop`)
  }
  if (!(await sendShown(run.page))) failures.push("parent Stop did not return to Send")
  await expectShown(run.page, "Cancelled", failures)
  // Child cancellation reports may retry; none may reopen the stopped parent.
  await sleep(1500)
  const after = await run.client.conversation.read(run.main.id)
  if (
    parentRestarted(
      checkpoint,
      readFileSync(run.acpRecording, "utf8"),
      beforeStop,
      after.messages,
    ) ||
    after.messages.find((turn) => turn.executionId === parent.turn.executionId)
      ?.status !== "cancelled"
  )
    failures.push(
      `a cancellation report restarted the stopped parent: ${JSON.stringify(
        after.messages
          .filter((turn) => !beforeStop.has(turn.executionId))
          .map((turn) => ({
            executionId: turn.executionId,
            status: turn.status,
            parts: turn.parts?.length ?? 0,
            text: turn.userText?.slice(0, 80),
            agent: turn.agent,
          })),
      )}`,
    )
  if (!(await sendShown(run.page))) failures.push("a report returned the parent to Stop")
  const next = prompt(run, STRESS.reply, step, " after Stop")
  const resumed = await send(run, run.main.id, next, failures)
  await settled(run, run.main.id, resumed, next, "completed", failures)
  const drained = await waitFor(async () => {
    const view = await readWithReviews(run.client, run.main.id)
    const answered = view.messages.some(
      (turn) =>
        hasAgentSource(turn, {
          conversationId: childIds[1],
          executionId: seedExecution,
        }) && turn.status === "completed",
    )
    return answered && view.queueComplete && view.messages.every(ended)
  }, 90_000)
  if (!drained)
    failures.push("the report held at Stop was not answered after the next turn")
}
