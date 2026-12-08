import {
  SAYS,
  STRESS,
  issueSaid,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { explain, issueCall, prompt, settled, turnText } from "../lib/stress-shared.mjs"
import { briefed, chooseLayout } from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "issueAnswers",
  default: 1,
  what: "times a lead thread asks on its issue and the person answers on the issue's page: the question entry lists its choices, a pick shows in Needs you too, Send there and ⌘↵ in Needs you race and the lead gets the label once, and the entry then reads Decided with it",
  shuffled: 460,
}

export default async function issueAnswerStep(run, step, failures) {
  const page = run.page
  const back = async () => {
    if (await page.locator("[data-decisions-view]").count())
      await page.keyboard.press("Escape")
    await chooseLayout(page, "Three columns")
    await openStressConversation(page, run.main.id, run.main.title)
  }
  const lead = randomUUID()
  run.checked.push(lead)
  run.failureConversationId = lead
  await run.client.conversation.create({ conversationId: lead, agent: run.stack.agent })
  const naming = prompt(run, STRESS.reply, step, " issue answer")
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
      title: `Issue answer ${step.index ?? 0} ${run.knobs.seed}`,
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
    await back()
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
  // The issue link sits in the bar above the page in front.
  const link = view.locator("[data-decisions-issue]")
  if (!reached || !(await link.count())) {
    failures.push("Needs you did not open on the issue's question with its issue link")
    await back()
    return
  }
  await link.click()
  await view.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})
  const detail = page.locator(`.issue-detail[aria-label^="#${number} "]`)
  const entry = detail.locator('[data-question-state="open"]')
  if (
    !(await entry
      .waitFor({ timeout: 15_000 })
      .then(() => true)
      .catch(() => false))
  ) {
    failures.push(`issue #${number}'s page shows no open question entry`)
    await back()
    return
  }
  const labels = await entry
    .locator("[data-question-choice]")
    .evaluateAll((each) => each.map((one) => one.getAttribute("data-question-choice")))
  const choices = [`${STRESS.answer} Safari first`, `${STRESS.answer} Firefox first`]
  if (JSON.stringify(labels) !== JSON.stringify(choices))
    failures.push(
      `the entry lists ${JSON.stringify(labels)}, not the ask's ${JSON.stringify(choices)}`,
    )
  const label = labels[0]
  await entry.locator(`[data-question-choice="${label}"] input`).click()
  await openOn(asked.askId)
  await onAsk.waitFor({ timeout: 10_000 }).catch(() => {})
  const shared = await onAsk
    .locator(`[data-decisions-choice="${label}"] input`)
    .isChecked()
    .catch(() => false)
  if (!shared) failures.push("the pick on the issue did not show in Needs you")
  await page.keyboard.press("Escape")
  await view.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})
  await page.evaluate(
    ({ askId }) => {
      const send = document.querySelector("[data-question-send]")
      send?.click()
      window.dispatchEvent(new CustomEvent("nessa:open-decisions", { detail: { askId } }))
    },
    { askId: asked.askId },
  )
  await page.keyboard.press("ControlOrMeta+Enter")
  await settled(
    run,
    lead,
    new Set(askView?.messages.map((each) => each.executionId) ?? []),
    label,
    "completed",
    failures,
  )
  if (await view.count()) await page.keyboard.press("Escape")
  const decided = detail.locator('[data-question-state="decided"]')
  const reads = await decided
    .waitFor({ timeout: 15_000 })
    .then(() => decided.textContent())
    .catch(() => null)
  if (!reads?.includes(label))
    failures.push(`the entry reads ${JSON.stringify(reads)}, not Decided ${label}`)
  await page.waitForTimeout(2_000)
  const answers = ((await readWithReviews(run.client, lead)).messages ?? []).filter(
    (each) => each.userText === label,
  ).length
  if (answers !== 1) failures.push(`the lead got the answer ${answers} times, not once`)
  await back()
}
