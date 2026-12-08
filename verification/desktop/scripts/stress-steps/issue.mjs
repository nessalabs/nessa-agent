import {
  ISSUE_PLAN,
  ISSUE_SPLIT_TITLE,
  ISSUE_UPDATE,
  ISSUE_UPDATE_BYTES,
  SAYS,
  STRESS,
  issueSaid,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import {
  expectShown,
  explain,
  followIssues,
  issueCall,
  prompt,
  send,
  settled,
  titleOf,
  turnText,
} from "../lib/stress-shared.mjs"
import { briefed } from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "issues",
  default: 1,
  what: "issues a lead thread works through the nessa-issues tools in a live turn (my_issues, read_issue, a plan, a 16 KiB update, a move to Review and a split, each at the version it read), then handed to another thread while person comments land, the new lead finding it and the old lead's late post and move refused",
  after: 250,
  make: (knobs) =>
    Array.from({ length: knobs.issues }, () => ({
      kind: "issue",
      comments: knobs.issueComments,
    })),
}

/**
 * issue: an issue refused (a parent that does not exist) leaves no thread
 * behind; an issue opened with a new lead thread (`startLead`), which the
 * gateway names after the issue and sends its brief, a turn the
 * lead runs once and finds the issue as led by; a turn sent from the
 * window works it through the `nessa-issues` tools (find, read,
 * plan, a 16 KiB update, Review and a split at the version it
 * read), and the gateway's issue.read holds each write. It is
 * handed to another thread in the same tick as `--issueComments`
 * person comments, which all land (each answered by an ack, a
 * cut body read whole through issue.readText); issue.list
 * shows it as a card counting its one split child, whose
 * subIssueOpened is on its timeline; the project's
 * issue.subscribe feed, followed from before the hand-off,
 * sends it again led by the new thread with the comments
 * counted, each frame starting where the last ended; the new
 * lead, sent its own brief, finds it, and the old lead's late post and move
 * are refused and change nothing
 */
/**
 * An issue opened with a new lead thread, which starts on its own brief,
 * then works through the built-in `nessa-issues` tools,
 * in turns the person sends from the window: the tool path a live turn
 * takes (relay, admission, issues service), not the tools called directly.
 * The person's side (open, hand off, comment, read) is `issue.*` on the
 * gateway, which no window surface calls yet.
 */
export default async function issueStep(run, step, failures) {
  const next = randomUUID()
  run.checked.push(next)
  const named = {}
  for (const [conversationId, who] of [[next, "next lead"]]) {
    run.failureConversationId = conversationId
    const naming = prompt(run, STRESS.reply, step, ` issue ${who}`)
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
    named[conversationId] = new Set(view.messages.map((each) => each.executionId))
  }
  const head = `Done when the issue tools hold r${step.index} s${run.knobs.seed}. `
  const description = head + "d".repeat(ISSUE_DESCRIPTION_BYTES - head.length)
  const issueTitle = `Issue tools r${step.index} s${run.knobs.seed}`
  let created
  const refusedTitle = `${issueTitle} under no parent`
  const before = new Set(
    (await run.client.conversation.list({})).conversations.map(
      (each) => each.conversationId,
    ),
  )
  const orphan = await issueCall(run, "issue.create", {
    projectId: "default",
    title: refusedTitle,
    startLead: { agent: run.stack.agent },
    parent: "iss_00000000000000000000000000000000",
  }).then(
    () => "opened",
    () => "refused",
  )
  if (orphan !== "refused")
    failures.push("an issue under a parent that does not exist was opened")
  const left = (await run.client.conversation.list({})).conversations.filter(
    (each) => !before.has(each.conversationId) && each.title === refusedTitle,
  )
  if (left.length)
    failures.push(
      `a refused issue left the thread it started: ${left.map((each) => each.conversationId).join(", ")}`,
    )
  try {
    created = await issueCall(run, "issue.create", {
      projectId: "default",
      title: issueTitle,
      description,
      startLead: { agent: run.stack.agent },
    })
  } catch (error) {
    failures.push(`issue.create was refused: ${explain(error)}`)
    return
  }
  const issueId = created.issue.issueId
  const lead = created.issue.lead?.threadId
  if (!lead || created.issue.status !== "working") {
    failures.push(
      `the issue opened ${created.issue.status} led by ${lead}, not working led by a new thread`,
    )
    return
  }
  run.checked.push(lead)
  run.failureConversationId = lead
  if ((await titleOf(run, lead)) !== issueTitle)
    failures.push(
      `the new lead thread is named ${JSON.stringify(await titleOf(run, lead))}`,
    )
  const leadBrief = await briefed(run, lead, created.issue, failures)
  if (!leadBrief) return
  named[lead] = leadBrief

  run.failureConversationId = lead
  await openStressConversation(run.page, lead, await titleOf(run, lead))
  const working = prompt(run, STRESS.issueWork, step)
  const workSeen = await send(run, lead, working, failures, named[lead])
  const { view: worked, turn: work } = await settled(
    run,
    lead,
    workSeen,
    working,
    "completed",
    failures,
  )
  if (!work) return
  await expectShown(run.page, SAYS.issueWorked, failures)
  const said = issueSaid(turnText(work), SAYS.issueWorked) ?? {}
  const refused = Object.entries(said).filter(([, value]) => value?.error)
  if (refused.length)
    failures.push(`the issue tools refused the lead: ${JSON.stringify(refused)}`)
  if (
    !said.mine?.issues?.some?.(
      (each) => each.issueId === issueId && each.yourRole === "lead",
    )
  )
    failures.push(`my_issues did not list the issue as led: ${JSON.stringify(said.mine)}`)
  const read = said.read?.issue
  if (read?.issueId !== issueId || read?.yourRole !== "lead")
    failures.push(`read_issue read ${JSON.stringify(read?.issueId)} as ${read?.yourRole}`)
  if (
    read?.descriptionBytes !== ISSUE_DESCRIPTION_BYTES ||
    typeof read?.description !== "string" ||
    Buffer.byteLength(read.description) > CUT_DESCRIPTION_BYTES + ELLIPSIS_BYTES ||
    !description.startsWith(read.description.replace(/…$/, ""))
  )
    failures.push(
      `read_issue's description is ${Buffer.byteLength(read?.description ?? "")} bytes of ${read?.descriptionBytes}, not the first ${CUT_DESCRIPTION_BYTES} of ${ISSUE_DESCRIPTION_BYTES}`,
    )
  for (const name of ["plan", "big"])
    if (
      !/^ent_[0-9a-f]{32}$/.test(said[name]?.entryId ?? "") ||
      said[name].issueId !== issueId
    )
      failures.push(`post_to_issue's ${name} answered ${JSON.stringify(said[name])}`)
  const again = said.again
  if (again?.issue?.status !== "review")
    failures.push(`the issue read ${again?.issue?.status} after move_issue, not review`)
  const bigShown = again?.entries?.find?.((each) => each.entryId === said.big?.entryId)
  if (
    bigShown?.bodyBytes !== ISSUE_UPDATE_BYTES ||
    Buffer.byteLength(bigShown?.body ?? "") > CUT_BODY_BYTES + ELLIPSIS_BYTES
  )
    failures.push(
      `read_issue shows the 16 KiB update as ${Buffer.byteLength(bigShown?.body ?? "")} bytes of ${bigShown?.bodyBytes}`,
    )
  if (!holds(said.text, description))
    failures.push("read_text did not answer the whole description")

  const afterWork = await issueCall(run, "issue.read", { issue: issueId })
  const byLead = (each) => each.author?.kind === "thread" && each.author.id === lead
  const planned = afterWork.entries.find((each) => each.entryId === said.plan?.entryId)
  if (
    !planned ||
    !byLead(planned) ||
    planned.intent !== "plan" ||
    planned.body !== ISSUE_PLAN
  )
    failures.push(`the plan reads back as ${JSON.stringify(planned)}`)
  const updated = afterWork.entries.find((each) => each.entryId === said.big?.entryId)
  if (
    !updated ||
    !byLead(updated) ||
    updated.intent !== "update" ||
    (await wholeBody(run, issueId, updated)) !== ISSUE_UPDATE
  )
    failures.push(
      `the 16 KiB update reads back as ${updated ? `${Buffer.byteLength(updated.body ?? "")} bytes, ${updated.intent}` : "missing"}`,
    )
  if (afterWork.issue.status !== "review")
    failures.push(`the gateway reads the issue ${afterWork.issue.status}, not review`)
  const { issues: listed } = await issueCall(run, "issue.list", {
    projectId: "default",
  })
  const children = listed.filter((each) => each.parentId === issueId)
  if (children.length !== 1 || children[0].title !== ISSUE_SPLIT_TITLE)
    failures.push(
      `split_issue left ${children.length} parts under the issue: ${JSON.stringify(children.map((each) => [each.title, each.status]))}`,
    )
  const card = listed.find((each) => each.issueId === issueId)
  if (!card || "description" in card || card.descriptionBytes !== ISSUE_DESCRIPTION_BYTES)
    failures.push(
      `issue.list shows the issue as ${JSON.stringify(card && { ...card, labels: undefined })}`,
    )
  if (afterWork.issue.childCount !== 1 || card?.childCount !== 1)
    failures.push(
      `the issue counts ${afterWork.issue.childCount} children in issue.read and ${card?.childCount} in issue.list after one split`,
    )
  if (
    !afterWork.entries.some(
      (each) =>
        each.event?.change === "subIssueOpened" &&
        each.event.childId === children[0]?.issueId,
    )
  )
    failures.push("the parent's timeline has no subIssueOpened for the split")

  const feed = await followIssues(run, "default")

  const markers = Array.from(
    { length: step.comments },
    (_, n) => `ic-r${step.index}-s${run.knobs.seed}-${n}`,
  )
  const bodies = markers.map((marker, n) =>
    n === 0
      ? `${marker} ${"c".repeat(ISSUE_UPDATE_BYTES - marker.length - 1)}`
      : `${marker} from the person`,
  )
  const [handed, ...commented] = await Promise.allSettled([
    issueCall(run, "issue.handOff", {
      issue: issueId,
      version: afterWork.issue.version,
      threadId: next,
    }),
    ...bodies.map((body) => issueCall(run, "issue.comment", { issue: issueId, body })),
  ])
  if (handed.status === "rejected")
    failures.push(
      `the hand-off beside the comments was refused: ${explain(handed.reason)}`,
    )
  commented.forEach((each, n) => {
    if (each.status === "rejected")
      failures.push(`comment ${markers[n]} was refused: ${explain(each.reason)}`)
    else if (!each.value?.entryId || "body" in each.value)
      failures.push(`comment ${markers[n]} was answered ${JSON.stringify(each.value)}`)
  })
  const afterHand = await issueCall(run, "issue.read", { issue: issueId })
  if (afterHand.issue.lead?.threadId !== next)
    failures.push(
      `the issue is led by ${afterHand.issue.lead?.threadId} after the hand-off`,
    )
  const handedAt = afterHand.entries.findIndex(
    (each) => each.event?.change === "handedTo" && each.event.threadId === next,
  )
  if (handedAt < 0) failures.push("the timeline has no handedTo event for the hand-off")
  for (const [n, body] of bodies.entries()) {
    const landed = []
    for (const each of afterHand.entries)
      if (
        each.kind === "comment" &&
        each.author?.kind === "person" &&
        (await wholeBody(run, issueId, each)) === body
      )
        landed.push(each)
    if (landed.length !== 1)
      failures.push(`comment ${markers[n]} is in issue.read ${landed.length} times`)
  }
  const shown = await feed.until((frame) =>
    frame.issues?.some(
      (each) =>
        each.issueId === issueId &&
        each.lead?.threadId === next &&
        each.entryCount >= afterHand.issue.entryCount,
    ),
  )
  if (!shown)
    failures.push(
      `issue.subscribe sent no frame with the hand-off and comments: ${JSON.stringify(feed.frames.map((frame) => frame.issues?.map((each) => [each.number, each.lead?.threadId, each.entryCount])))}`,
    )
  for (const [n, frame] of feed.frames.entries()) {
    const after = n === 0 ? feed.reply.head : feed.frames[n - 1].cursor
    if (
      frame.after?.changeSeq !== after?.changeSeq ||
      frame.cursor.changeSeq <= after.changeSeq
    )
      failures.push(
        `issue.changed frame ${n} runs ${JSON.stringify([frame.after, frame.cursor])} after ${JSON.stringify(after)}`,
      )
  }
  await feed.stop()
  if (failures.length) return

  run.failureConversationId = next
  const nextBrief = await briefed(run, next, afterHand.issue, failures)
  if (!nextBrief) return
  named[next] = nextBrief
  await openStressConversation(run.page, next, await titleOf(run, next))
  const finding = prompt(run, STRESS.issueMine, step)
  const findSeen = await send(run, next, finding, failures, named[next])
  const { turn: found } = await settled(
    run,
    next,
    findSeen,
    finding,
    "completed",
    failures,
  )
  if (!found) return
  await expectShown(run.page, SAYS.issueMine, failures)
  const mine = issueSaid(turnText(found), SAYS.issueMine)?.mine
  if (
    !mine?.issues?.some?.((each) => each.issueId === issueId && each.yourRole === "lead")
  )
    failures.push(
      `the new lead's my_issues does not list the issue: ${JSON.stringify(mine)}`,
    )

  run.failureConversationId = lead
  await openStressConversation(run.page, lead, await titleOf(run, lead))
  const version = again?.issue?.version ?? afterWork.issue.version
  const late = prompt(
    run,
    STRESS.issueLate,
    step,
    ` args:${JSON.stringify({ issueId, version })} :args`,
  )
  const lateSeen = await send(
    run,
    lead,
    late,
    failures,
    new Set(worked.messages.map((each) => each.executionId)),
  )
  const { turn: lateTurn } = await settled(
    run,
    lead,
    lateSeen,
    late,
    "completed",
    failures,
  )
  if (!lateTurn) return
  await expectShown(run.page, SAYS.issueLate, failures)
  const lateSaid = issueSaid(turnText(lateTurn), SAYS.issueLate) ?? {}
  for (const name of ["post", "move"])
    if (!LATE_REFUSALS.includes(lateSaid[name]?.error))
      failures.push(
        `the old lead's late ${name} answered ${JSON.stringify(lateSaid[name])}, not one of ${LATE_REFUSALS.join(", ")}`,
      )
  const afterLate = await issueCall(run, "issue.read", { issue: issueId })
  const lateEntries = afterLate.entries.slice(handedAt + 1).filter(byLead)
  if (lateEntries.length)
    failures.push(`the old lead wrote ${lateEntries.length} entries after the hand-off`)
  if (
    afterLate.issue.version !== afterHand.issue.version ||
    afterLate.issue.status !== afterHand.issue.status ||
    afterLate.issue.lead?.threadId !== next
  )
    failures.push(
      `the late move changed the issue: ${afterHand.issue.status} v${afterHand.issue.version} to ${afterLate.issue.status} v${afterLate.issue.version}`,
    )
  log(
    `issue step ${JSON.stringify({
      issueId,
      lead,
      next,
      versions: {
        read: read?.version,
        moved: again?.issue?.version,
        handed: afterHand.issue.version,
      },
      child: children[0]?.issueId,
      comments: markers,
      late: lateSaid,
    })}`,
  )
  await openStressConversation(run.page, run.main.id, run.main.title)
}

/**
 * An entry's whole body: a page that could not hold it whole shows its
 * preview, marked `bodyCut`, and `issue.readText` gives the rest.
 */
async function wholeBody(run, issueId, entry) {
  if (!entry?.bodyCut) return entry?.body
  const { text } = await issueCall(run, "issue.readText", {
    issue: issueId,
    entryId: entry.entryId,
    field: "body",
  })
  return text
}

/** The `issue` step's description: past what `read_issue` shows of it. */
const ISSUE_DESCRIPTION_BYTES = 4096

/** How much of a description, and of an entry's body, `read_issue` shows. */
const CUT_DESCRIPTION_BYTES = 2048

const CUT_BODY_BYTES = 1024

/** The mark a cut text may end with. */
const ELLIPSIS_BYTES = Buffer.byteLength("…")

/** How the issue tools refuse a thread no longer on the issue. */
const LATE_REFUSALS = ["issue_stale", "issue_not_found", "issue_not_permitted"]

/** Whether `value`, or anything inside it, is `wanted`. */
const holds = (value, wanted) =>
  value === wanted ||
  (value !== null &&
    typeof value === "object" &&
    Object.values(value).some((each) => holds(each, wanted)))
