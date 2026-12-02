import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { css } from "../lib/selectors.mjs"
import { join } from "node:path"
import {
  openStressConversation,
  selectedStressConversation,
} from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  choose,
  ended,
  expectShown,
  prompt,
  send,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "threads",
  default: 1,
  what: "turns that hand work to another thread and wait for its report",
  shuffled: 90,
}

/**
 * delegate: the agent creates a thread and messages it; the thread's
 * report comes back as a turn of its own
 */
export default async function delegateStep(run, step, failures) {
  const text = prompt(run, STRESS.delegate, step)
  const seen = await send(run, run.main.id, text, failures)
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  if (!turn) return
  await expectShown(run.page, SAYS.delegated, failures)
  // The thread's turn ends, and its report wakes this conversation.
  const report = await waitFor(async () => {
    const view = await run.client.conversation.read(run.main.id)
    return view.messages.find(
      (each) =>
        !seen.has(each.executionId) &&
        each.userText.startsWith(STRESS.report) &&
        ended(each),
    )
  }, 90_000)
  if (!report)
    failures.push("the thread's report never reached the conversation that sent it")
  else if (report.status !== "completed")
    failures.push(`the report's turn ended ${report.status}`)
  else {
    await expectShown(run.page, SAYS.report, failures)
    await reportLine(run, report, failures)
    // Copy through the person's Fork command; the report keeps its author
    // in the saved handoff, copied transcript and the next model's history.
    const listed = new Set(
      (await run.client.conversation.list({})).conversations.map(
        (each) => each.conversationId,
      ),
    )
    await choose(run.page, run.main.id, "Fork")
    const forkId = await waitFor(async () => {
      const { conversations } = await run.client.conversation.list({})
      return conversations.find((each) => !listed.has(each.conversationId))
        ?.conversationId
    }, 15_000)
    if (!forkId) {
      failures.push("the agent-report conversation never forked")
      return
    }
    run.checked.push(forkId)
    const forked = await run.client.conversation.read(forkId)
    const copied = forked.handoffs
      .flatMap((each) => each.turns ?? [])
      .find((each) => each.said === report.userText)
    if (
      copied?.agent?.conversationId !== report.agent?.conversationId ||
      copied?.agent?.executionId !== report.agent?.executionId
    )
      failures.push("the fork's saved report lost its agent origin")
    const line = run.page
      .locator(css.focusedPane)
      .locator(css.threadReport)
      .filter({
        has: run.page.locator(
          `${css.chatPill}[data-chat-pill="${report.agent?.conversationId}"]`,
        ),
      })
      .first()
    if (
      !(await line
        .waitFor({ state: "visible", timeout: 15_000 })
        .then(() => true)
        .catch(() => false))
    )
      failures.push("the copied report lost its agent label in the fork")
    else if (run.evidence)
      await line.screenshot({
        path: join(run.evidence, `fork-agent-report-${run.engine}.png`),
      })
    const inFork = prompt(run, STRESS.reply, step, " after agent report fork")
    const forkSeen = await send(run, forkId, inFork, failures, new Set())
    const { turn: next } = await settled(
      run,
      forkId,
      forkSeen,
      inFork,
      "completed",
      failures,
    )
    const reply = (next?.parts ?? []).map((part) => part.text ?? "").join("")
    if (!reply.includes(`"agent":${JSON.stringify(report.agent)}`))
      failures.push(
        "the fork's first model input lost the copied report's typed agent origin",
      )
    await openStressConversation(run.page, run.main.id, run.main.title)
  }
}

/**
 * Two panes side by side are regions of one flat chat surface, not cards
 * (`flatSurfaceFailures`): one hairline between them, mid-gutter.
 */
/**
 * The window shows a thread's report as one line — the thread's chat as a
 * pill with its title, and what it did — never the report's text or ids;
 * pressed, the pill brings that chat to the front, in the focused pane.
 */
async function reportLine(run, report, failures) {
  const thread = /^\[Thread report\] Thread (\S+) /.exec(report.userText)?.[1]
  if (!thread) {
    failures.push(`the report did not name its thread: ${report.userText.slice(0, 120)}`)
    return
  }
  const watchedTurn = /\(execution ([^)]+)\):/.exec(report.userText)?.[1]
  if (
    !watchedTurn ||
    report.agent?.conversationId !== thread ||
    report.agent.executionId !== watchedTurn
  )
    failures.push("the thread report did not retain its child agent as the author")
  const line = run.page.locator(css.threadReport).filter({
    has: run.page.locator(`[data-chat-pill="${thread}"]`),
  })
  const shown = await line
    .first()
    .waitFor({ timeout: 15_000 })
    .then(() => true)
    .catch(() => false)
  if (!shown) {
    failures.push("the thread's report is not one line with the thread's pill")
    return
  }
  const title = await titleOf(run, thread)
  const said = (await line.first().innerText()).replace(/\s+/g, " ").trim()
  if (
    !said.startsWith("Agent report from ") ||
    !said.includes(title) ||
    !said.endsWith("responded")
  )
    failures.push(`the report line does not name its agent: "${said}"`)
  if (run.evidence)
    await line.first().screenshot({
      path: join(run.evidence, `thread-report-${run.engine}.png`),
    })
  if (
    /finished the turn you sent it|execution /.test(
      await run.page.locator(css.pane).first().innerText(),
    )
  )
    failures.push("the window shows the report's text, not just its line")
  await line.first().locator(`[data-chat-pill="${thread}"]`).click()
  // In front: the focused pane shows it, which its list row says.
  const front = await waitFor(
    async () =>
      (await selectedStressConversation(run.page, await titleOf(run, thread))) === thread,
    10_000,
  )
  if (!front)
    failures.push("pressing the report's pill did not bring its chat to the front")
  await openStressConversation(run.page, run.main.id, run.main.title)
}
