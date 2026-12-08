import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { explain, fold, issueCall, prompt } from "../lib/stress-shared.mjs"
import { briefed, chooseLayout, projectShot } from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "turnProgresses",
  default: 1,
  what: "times a task's lead and helper run a turn whose agent publishes a plan: the owner row counts the lead's run time up on the window's clock, the helper row shows its plan as a bar and 1/3, and once both are stopped the run time is gone",
  shuffled: 430,
}

/**
 * A turn's run time and plan on a task's page: a lead and a helper each
 * run a turn whose agent publishes a plan of three steps, one done. The
 * owner row counts the lead's time up, the helper row shows 1/3 with its
 * bar, and once both are stopped no run time is shown
 * (docs/state/services/sdk/turn-progress.md).
 */
export default async function turnProgressStep(run, step, failures) {
  const page = run.page
  const [lead, helper] = [randomUUID(), randomUUID()]
  run.checked.push(lead, helper)
  run.failureConversationId = lead
  for (const id of [lead, helper])
    await run.client.conversation.create({ conversationId: id, agent: run.stack.agent })
  const title = `Turn progress ${step.index ?? 0} ${run.knobs.seed}`
  let created
  try {
    created = await issueCall(run, "issue.create", {
      projectId: "default",
      title,
      leadThreadId: lead,
    })
  } catch (error) {
    failures.push(`issue.create was refused: ${explain(error)}`)
    return
  }
  if (!(await briefed(run, lead, created.issue, failures))) return
  const current = await issueCall(run, "issue.read", { issue: created.issue.issueId })
  try {
    await issueCall(run, "issue.setHelper", {
      issue: created.issue.issueId,
      version: current.issue.version,
      threadId: helper,
      helping: true,
    })
  } catch (error) {
    failures.push(`issue.setHelper was refused: ${explain(error)}`)
    return
  }
  for (const [id, extra] of [
    [lead, " lead"],
    [helper, " helper"],
  ])
    await run.client.conversation.submit(
      run.client.conversation.prepare(id, prompt(run, STRESS.planned, step, extra)),
    )
  const listed = await waitFor(async () => {
    const { conversations } = await run.client.conversation.list({})
    const of = (id) => conversations.find((each) => each.conversationId === id)
    return of(lead)?.runningSinceMs !== undefined && of(helper)?.plan ? of(helper) : null
  }, 30_000)
  if (!listed) {
    failures.push("the list never showed both turns running with a start and a plan")
    return
  }
  if (listed.plan.completed !== 1 || listed.plan.total !== 3)
    failures.push(
      `the helper's plan listed as ${JSON.stringify(listed.plan)}, not 1 of 3`,
    )
  try {
    await chooseLayout(page, "Issues")
    const side = page.locator(".issues-side")
    await side.waitFor({ timeout: 15_000 })
    await side.locator("[data-row]", { hasText: "Tasks" }).first().click()
    const row = page.locator(".issues-list-row", { hasText: title })
    await row.waitFor({ timeout: 15_000 })
    await row.click()
    const owner = page.locator(".issues-page .issue-owner")
    await owner.waitFor({ timeout: 10_000 })
    const clock = owner.locator(".issue-owner-lead .issue-owner-state")
    const shown = /^(\d+m \d{2}s|\d+h \d{2}m)$/
    const first = await waitFor(async () => {
      const text = (
        await clock
          .first()
          .innerText()
          .catch(() => "")
      ).trim()
      return shown.test(text) ? text : null
    }, 15_000)
    if (!first)
      failures.push(
        `the owner row shows ${fold(await owner.innerText())}, not the lead's run time`,
      )
    else {
      const later = await waitFor(async () => {
        const text = (
          await clock
            .first()
            .innerText()
            .catch(() => "")
        ).trim()
        return shown.test(text) && text !== first ? text : null
      }, 5_000)
      if (!later) failures.push(`the lead's run time stayed at ${first}`)
    }
    await owner.locator(".issue-helpers-sum").click()
    const steps = owner.locator(".issue-helper-steps").first()
    const read = await waitFor(async () => {
      const text = (await steps.innerText().catch(() => "")).trim()
      return text === "1/3" ? text : null
    }, 15_000)
    if (!read)
      failures.push(
        `the helper row shows ${fold(
          await owner
            .locator(".issue-helper")
            .first()
            .innerText()
            .catch(() => ""),
        )}, not 1/3`,
      )
    const said = await steps
      .getByRole("meter")
      .getAttribute("aria-valuetext")
      .catch(() => null)
    if (said !== "1 of 3 steps done")
      failures.push(`the helper's plan bar says ${JSON.stringify(said)}`)
    await projectShot(run, "turn-progress")
    const { executionTargets } = await import("@nessa/client")
    for (const id of [lead, helper]) {
      const view = await run.client.conversation.read(id)
      const running = view.messages.find((turn) => turn.status === "running")
      const target = executionTargets(view).find(
        (candidate) => candidate.executionId === running?.executionId,
      )
      if (target) await run.client.conversation.stop(target)
      else failures.push(`${id} had no running turn to stop`)
    }
    const stopped = await waitFor(async () => {
      const text = (
        await clock
          .first()
          .innerText()
          .catch(() => "")
      ).trim()
      return shown.test(text) ? null : true
    }, 30_000)
    if (!stopped) failures.push("the owner row kept a run time after the lead stopped")
  } finally {
    await chooseLayout(page, "Three columns")
    await openStressConversation(page, run.main.id, run.main.title)
  }
}
