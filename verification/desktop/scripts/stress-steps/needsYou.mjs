import {
  SAYS,
  STRESS,
  issueSaid,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  explain,
  issueCall,
  measureDecisions,
  prompt,
  settled,
  turnText,
} from "../lib/stress-shared.mjs"
import { briefed, chooseLayout } from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "needsYous",
  default: 1,
  what: "times a lead thread asks on its issue in the Issues layout and the person answers in Needs you: it opens on that ask with k / n, J and K step, Open task #n shows the task's page, the 1 key picks and ⌘↵ sends the label to the lead once, and the answered ask is never offered again",
  shuffled: 450,
}

/**
 * Needs you in the Issues layout: a lead thread asks on its issue, the
 * viewer opens on that ask titled Needs you with "k / n", J and K step,
 * Open task #n closes it on the task's page, the number key picks and
 * ⌘↵ sends the label as the person's message to the lead, once, and the
 * viewer never offers that ask again (docs/state/services/desktop/
 * workspace/needs-you-viewer.md).
 */
export default async function needsYouStep(run, step, failures) {
  const page = run.page
  const lead = randomUUID()
  run.checked.push(lead)
  run.failureConversationId = lead
  await run.client.conversation.create({ conversationId: lead, agent: run.stack.agent })
  const naming = prompt(run, STRESS.reply, step, " needs you")
  await run.client.conversation.submit(run.client.conversation.prepare(lead, naming))
  const { view: named } = await settled(
    run,
    lead,
    new Set(),
    naming,
    "completed",
    failures,
  )
  if (failures.length) return
  let created
  try {
    created = await issueCall(run, "issue.create", {
      projectId: "default",
      title: `Needs you ${step.index ?? 0} ${run.knobs.seed}`,
      leadThreadId: lead,
    })
  } catch (error) {
    failures.push(`issue.create was refused: ${explain(error)}`)
    return
  }
  const { issueId, number } = created.issue
  const brief = await briefed(run, lead, created.issue, failures)
  if (!brief) return
  await chooseLayout(page, "Issues")
  await page.locator(".issues-side").waitFor({ timeout: 15_000 })
  const asking = prompt(
    run,
    STRESS.issueAsk,
    step,
    ` args:${JSON.stringify({ issueId })} :args`,
  )
  await run.client.conversation.submit(run.client.conversation.prepare(lead, asking))
  const { view: askView, turn } = await settled(
    run,
    lead,
    new Set([...(named?.messages.map((each) => each.executionId) ?? []), ...brief]),
    asking,
    "completed",
    failures,
  )
  const asked = turn ? issueSaid(turnText(turn), SAYS.issueAsked)?.ask : undefined
  if (!asked?.askId) {
    failures.push(`ask_on_issue answered ${JSON.stringify(asked)}`)
    await chooseLayout(page, "Three columns")
    await openStressConversation(page, run.main.id, run.main.title)
    return
  }
  const openOn = (askId) =>
    page.evaluate(
      (detail) =>
        window.dispatchEvent(new CustomEvent("nessa:open-decisions", { detail })),
      { askId },
    )
  const view = page.locator("[data-decisions-view]")
  const onAsk = view.locator(`[data-decisions-decide="${asked.askId}"]`)
  const reached = await waitFor(async () => {
    await openOn(asked.askId)
    const shown = await onAsk
      .waitFor({ timeout: 2_000 })
      .then(() => true)
      .catch(() => false)
    if (!shown && (await view.count())) await page.keyboard.press("Escape")
    return shown
  }, 20_000)
  if (!reached) {
    failures.push("Needs you did not open on the issue's question")
    await chooseLayout(page, "Three columns")
    await openStressConversation(page, run.main.id, run.main.title)
    return
  }
  const counter = view.locator("[data-decisions-of]")
  const counted = async () =>
    /^(\d+) \/ (\d+)$/.exec(
      ((await counter.textContent().catch(() => "")) ?? "").replace(/\s+/g, " ").trim(),
    )
  const count = await counted()
  if (!count || Number(count[1]) < 1 || Number(count[1]) > Number(count[2]))
    failures.push(
      `Needs you counts ${JSON.stringify(await counter.textContent().catch(() => null))}`,
    )
  await measureDecisions(page, asked.askId, "in the Issues layout", failures)
  const total = Number(count?.[2] ?? 0)
  if (total > 1) {
    const at = Number(count?.[1] ?? 1)
    await page.keyboard.press(at < total ? "j" : "k")
    const moved = await waitFor(async () => (await onAsk.count()) === 0, 5_000)
    if (!moved) failures.push("J or K did not step to another decision")
    await page.keyboard.press(at < total ? "k" : "j")
    if (!(await waitFor(async () => (await onAsk.count()) === 1, 5_000)))
      failures.push("stepping back did not return to the issue's question")
  }
  // The issue link sits in the bar above the page in front.
  const link = view.locator("[data-decisions-issue]")
  const linked = await waitFor(
    async () => (await link.textContent().catch(() => null)) === `Open task #${number}`,
    10_000,
  )
  if (!linked)
    failures.push(
      `the issue link reads ${JSON.stringify(await link.textContent().catch(() => null))}, not Open task #${number}`,
    )
  else {
    await link.click()
    await view.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {
      failures.push("Open task did not close Needs you")
    })
    await page
      .locator(`.issue-detail[aria-label^="#${number} "]`)
      .waitFor({ timeout: 10_000 })
      .catch(() => failures.push(`Open task did not show task #${number}'s page`))
    await openOn(asked.askId)
    await onAsk.waitFor({ timeout: 10_000 }).catch(() => {
      failures.push("Needs you did not open again on the issue's question")
    })
  }
  if (failures.length) {
    await chooseLayout(page, "Three columns")
    await openStressConversation(page, run.main.id, run.main.title)
    return
  }
  const first = await onAsk
    .locator("[data-decisions-choice]")
    .first()
    .getAttribute("data-decisions-choice")
  await page.keyboard.press("1")
  const checked = await waitFor(
    () =>
      onAsk
        .locator(`[data-decisions-choice="${first}"] input`)
        .isChecked()
        .catch(() => false),
    5_000,
  )
  if (!checked) failures.push("the 1 key did not pick the first choice")
  await page.keyboard.press("ControlOrMeta+Enter")
  await settled(
    run,
    lead,
    new Set(askView?.messages.map((each) => each.executionId) ?? []),
    first,
    "completed",
    failures,
  )
  const offered = await onAsk
    .waitFor({ state: "detached", timeout: 15_000 })
    .then(() => false)
    .catch(() => true)
  if (offered) failures.push("Needs you still offers the question the person answered")
  const answered = async () =>
    ((await readWithReviews(run.client, lead)).messages ?? []).filter(
      (each) => each.userText === first,
    ).length
  await page.waitForTimeout(2_000)
  const answers = await answered()
  if (answers !== 1) failures.push(`the lead got the answer ${answers} times, not once`)
  if (await view.count()) await page.keyboard.press("Escape")
  await chooseLayout(page, "Three columns")
  await openStressConversation(page, run.main.id, run.main.title)
}
