import {
  ISSUE_UPDATE_BYTES,
  SAYS,
  STRESS,
  issueSaid,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { log } from "../lib/cli.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import {
  INSTANCE,
  explain,
  issueCall,
  prompt,
  settled,
  titleOf,
  turnText,
} from "../lib/stress-shared.mjs"
import { briefed } from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "issueDeliveries",
  default: 1,
  what: "comments racing a hand-off and a running turn reach exactly one lead turn each, read from the conversations' records: the old lead's untaken notes withdrawn, the new lead's taken; a comment just before a gateway kill still reaches the lead once; a deleted lead frees the issue; and a question asked on the issue (ask_on_issue) is a Decision the issue points at",
  after: 260,
  make: (knobs) =>
    Array.from({ length: knobs.issueDeliveries }, () => ({
      kind: "issueDelivery",
      comments: Math.max(1, knobs.issueComments),
    })),
}

/**
 * A person's issue comments reach the issue's lead thread as next-turn
 * notes, exactly once each, while a hand-off races them and a turn runs
 * (docs/state/services/gateway/issue-agent-delivery.md). Everything is
 * read from the conversations' records, never from a reply. Then: a
 * comment just before a gateway kill still reaches the lead once; a
 * question asked on the issue is a Decision the issue points at; and a
 * deleted lead frees the issue. The check-then-hand-off-then-take window
 * itself is forced in a Rust test; this step is the concurrency around it.
 */
export default async function issueDeliveryStep(run, step, failures) {
  const old = randomUUID()
  const next = randomUUID()
  run.checked.push(old, next)
  const seen = {}
  for (const [conversationId, who] of [
    [old, "old lead"],
    [next, "new lead"],
  ]) {
    run.failureConversationId = conversationId
    const naming = prompt(run, STRESS.reply, step, ` delivery ${who}`)
    await run.client.conversation.create({ conversationId, agent: run.stack.agent })
    await run.client.conversation.submit(
      run.client.conversation.prepare(conversationId, naming),
    )
    const { view } = await settled(
      run,
      conversationId,
      new Set(),
      naming,
      "completed",
      failures,
    )
    if (failures.length) return
    seen[conversationId] = new Set(view.messages.map((each) => each.executionId))
  }
  const tag = `r${step.index}-s${run.knobs.seed}`
  const ownTitles = { [old]: await titleOf(run, old), [next]: await titleOf(run, next) }
  let created
  try {
    created = await issueCall(run, "issue.create", {
      projectId: "default",
      title: `Comment delivery ${tag}`,
      leadThreadId: old,
    })
  } catch (error) {
    failures.push(`issue.create was refused: ${explain(error)}`)
    return
  }
  const issueId = created.issue.issueId
  if (!(await briefed(run, old, created.issue, failures))) return
  const markers = Array.from({ length: step.comments }, (_, n) => `ic-${tag}-${n}`)
  const bodies = markers.map((marker, n) =>
    n === 0
      ? `${marker} ${"c".repeat(ISSUE_UPDATE_BYTES - marker.length - 1)}`
      : `${marker} from the person`,
  )
  const notesOf = async (conversationId) =>
    (await run.client.conversation.read(conversationId)).notes ?? []
  const markerOf = (note) => markers.find((marker) => note.text.includes(`${marker} `))

  const delay = (run.knobs.seed * 31 + step.index * 17) % 400
  const holding = prompt(run, STRESS.issueNotes, step, " old")
  const [handed, , ...commented] = await Promise.allSettled([
    sleep(delay).then(() =>
      issueCall(run, "issue.handOff", {
        issue: issueId,
        version: created.issue.version,
        threadId: next,
      }),
    ),
    run.client.conversation.submit(run.client.conversation.prepare(old, holding)),
    ...bodies.map((body) => issueCall(run, "issue.comment", { issue: issueId, body })),
  ])
  if (handed.status === "rejected")
    failures.push(`the hand-off in the race was refused: ${explain(handed.reason)}`)
  commented.forEach((each, n) => {
    if (each.status === "rejected")
      failures.push(`comment ${markers[n]} was refused: ${explain(each.reason)}`)
  })
  if (failures.length) return
  run.failureConversationId = old
  const { view: oldView } = await settled(
    run,
    old,
    seen[old],
    holding,
    "completed",
    failures,
  )
  if (failures.length) return
  seen[old] = new Set(oldView.messages.map((each) => each.executionId))

  const placed = async () => {
    const [inOld, inNext] = await Promise.all([notesOf(old), notesOf(next)])
    return markers.every(
      (marker) =>
        inOld.some(
          (note) => markerOf(note) === marker && note.deliveryState === "assigned",
        ) ||
        inNext.some(
          (note) =>
            markerOf(note) === marker &&
            ["assigned", "pending"].includes(note.deliveryState),
        ),
    )
  }
  if (!(await waitFor(placed, 30_000))) {
    const [inOld, inNext] = await Promise.all([notesOf(old), notesOf(next)])
    failures.push(
      `the comments did not settle in one lead: ${JSON.stringify({
        old: inOld.map((note) => [
          markerOf(note),
          note.deliveryState,
          note.retiredReason,
        ]),
        next: inNext.map((note) => [markerOf(note), note.deliveryState]),
      })}`,
    )
    return
  }
  run.failureConversationId = next
  for (let turn = 0; turn <= Math.ceil(markers.length / 8); turn += 1) {
    const waiting = (await notesOf(next)).some(
      (note) => markerOf(note) && note.deliveryState === "pending",
    )
    if (!waiting) break
    const taking = prompt(run, STRESS.issueNotes, step, ` next ${turn}`)
    await run.client.conversation.submit(run.client.conversation.prepare(next, taking))
    const { view } = await settled(run, next, seen[next], taking, "completed", failures)
    if (failures.length) return
    seen[next] = new Set(view.messages.map((each) => each.executionId))
  }

  const [inOld, inNext] = await Promise.all([notesOf(old), notesOf(next)])
  for (const marker of markers) {
    const mine = [...inOld, ...inNext].filter((note) => markerOf(note) === marker)
    const taken = mine.filter((note) => note.deliveryState === "assigned")
    if (taken.length !== 1)
      failures.push(
        `comment ${marker} was taken ${taken.length} times: ${JSON.stringify(mine.map((note) => [note.deliveryState, note.retiredReason]))}`,
      )
    if (mine.some((note) => note.deliveryState === "pending"))
      failures.push(`comment ${marker} is still waiting after the new lead's turns`)
  }
  for (const note of inOld.filter(markerOf))
    if (
      note.deliveryState !== "assigned" &&
      !(note.deliveryState === "retired" && note.retiredReason === "withdrawn")
    )
      failures.push(
        `the old lead's note for ${markerOf(note)} is ${note.deliveryState}/${note.retiredReason}, not taken or withdrawn`,
      )
  const long = [...inOld, ...inNext].find((note) => markerOf(note) === markers[0])
  if (!long?.text.includes("read_text"))
    failures.push("the 16 KiB comment's note does not point at read_text")
  if (failures.length) return

  const crashed = `ic-${tag}-crash`
  markers.push(crashed)
  try {
    await issueCall(run, "issue.comment", {
      issue: issueId,
      body: `${crashed} before the crash`,
    })
  } catch (error) {
    failures.push(`the comment before the crash was refused: ${explain(error)}`)
    return
  }
  const restarted = await run.restartConsole.during(run.opened, async () => {
    const before = failures.length
    const client = run.client
    run.restarts += 1
    await run.stack.gateway.restart("SIGKILL")
    client.close()
    run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
    if (!(await run.restartConsole.readable(60_000)))
      failures.push("the window did not read again after the crash")
    return failures.length === before
  })
  if (restarted === false || failures.length) return
  const waitingNote = await waitFor(
    async () =>
      (await notesOf(next)).some(
        (note) => markerOf(note) === crashed && note.deliveryState === "pending",
      ),
    60_000,
  )
  if (!waitingNote) {
    failures.push("the comment before the crash never reached the lead after the restart")
    return
  }
  const afterCrash = prompt(run, STRESS.issueNotes, step, " crash")
  await run.client.conversation.submit(run.client.conversation.prepare(next, afterCrash))
  const { view: crashView } = await settled(
    run,
    next,
    seen[next],
    afterCrash,
    "completed",
    failures,
  )
  if (failures.length) return
  seen[next] = new Set(crashView.messages.map((each) => each.executionId))
  const crashNotes = (await notesOf(next)).filter((note) => markerOf(note) === crashed)
  if (
    crashNotes.length !== 1 ||
    crashNotes[0].deliveryState !== "assigned" ||
    (await notesOf(old)).some((note) => markerOf(note) === crashed)
  )
    failures.push(
      `the comment before the crash has ${crashNotes.length} notes: ${JSON.stringify(
        crashNotes.map((note) => ({
          state: note.deliveryState,
          takenBy: note.executionId,
          after: note.afterExecutionId,
          acceptedAtMs: note.acceptedAtMs,
        })),
      )}; the new lead's last turns: ${JSON.stringify(
        crashView.messages.slice(-4).map((each) => ({
          executionId: each.executionId,
          said: each.userText.slice(0, 60),
          status: each.status,
          resumedFrom: each.resumedFrom,
          retried: each.retried,
        })),
      )}`,
    )

  const asking = prompt(
    run,
    STRESS.issueAsk,
    step,
    ` args:${JSON.stringify({ issueId })} :args`,
  )
  await run.client.conversation.submit(run.client.conversation.prepare(next, asking))
  const { view: askView, turn: askTurn } = await settled(
    run,
    next,
    seen[next],
    asking,
    "completed",
    failures,
  )
  if (!askTurn) return
  seen[next] = new Set(askView.messages.map((each) => each.executionId))
  const asked = issueSaid(turnText(askTurn), SAYS.issueAsked)?.ask
  if (!asked?.askId || !/^ent_[0-9a-f]{32}$/.test(asked?.entryId ?? ""))
    failures.push(`ask_on_issue answered ${JSON.stringify(asked)}`)
  else {
    const read = await issueCall(run, "issue.read", { issue: issueId })
    const entry = read.entries.find((each) => each.entryId === asked.entryId)
    if (
      entry?.intent !== "question" ||
      entry?.decision?.decisionId !== asked.askId ||
      entry?.decision?.threadId !== next
    )
      failures.push(`the question reads back as ${JSON.stringify(entry)}`)
    const { decisions } = await run.client.conversation.decisions(next)
    if (!decisions?.some?.((each) => each.ask?.askId === asked.askId))
      failures.push("the question is not a Decision in the lead's conversation")
  }
  if (failures.length) return
  for (const [thread, title] of Object.entries(ownTitles))
    if ((await titleOf(run, thread)) !== title)
      failures.push(
        `a thread the person handed the task to was renamed from ${JSON.stringify(title)} to ${JSON.stringify(await titleOf(run, thread))}`,
      )

  run.deleted.add(next)
  run.checked.splice(run.checked.indexOf(next), 1)
  await run.client.conversation.delete(next)
  const freed = `ic-${tag}-freed`
  await issueCall(run, "issue.comment", {
    issue: issueId,
    body: `${freed} after delete`,
  })
  const ended = await waitFor(async () => {
    const read = await issueCall(run, "issue.read", { issue: issueId })
    return !read.issue.lead && read.issue.status === "todo"
  }, 60_000)
  if (!ended) {
    const read = await issueCall(run, "issue.read", { issue: issueId })
    failures.push(
      `the deleted lead still leads the issue: ${read.issue.status} led by ${read.issue.lead?.threadId}`,
    )
  }
  if ((await notesOf(old)).some((note) => note.text.includes(freed)))
    failures.push("a comment after the delete reached a thread that no longer leads")
  log(
    `issueDelivery step ${JSON.stringify({ issueId, old, next, delay, markers, asked })}`,
  )
}
