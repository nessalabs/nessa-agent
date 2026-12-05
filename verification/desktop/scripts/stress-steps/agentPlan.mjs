import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { css, selectorFor } from "../lib/selectors.mjs"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { prompt, send, settled, titleOf } from "../lib/stress-shared.mjs"
import { randomUUID } from "node:crypto"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "agentPlans",
  default: 1,
  what: "turns where the agent keeps a plan with update_plan (one refused): the Plan pill above the composer counts it, its panel shows each step's status and note, and a pill removed with its × comes back on the next visit",
  after: 310,
}

/**
 * agentPlan: the agent keeps a plan with update_plan, one call refused;
 * the gateway's view gives the last good plan, the Plan pill reads it,
 * its calls are not drawn as steps, scroll-to-latest sits at the tray row's end, the panel shows
 * done, skipped (with its note) and pending, Escape gives focus back to
 * the pill, a pill removed with its × leaves no empty band, and it is
 * back on the next visit
 */
export default async function agentPlanStep(run, step, failures) {
  const page = run.page
  await openStressConversation(page, run.main.id, run.main.title)
  const text = prompt(run, STRESS.agentPlan, step)
  const seen = await send(run, run.main.id, text, failures)
  const { turn, view } = await settled(
    run,
    run.main.id,
    seen,
    text,
    "completed",
    failures,
  )
  if (!turn) return
  const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  const expected = `${SAYS.planKept}3 | plan_step_text | 2`
  if (!said.includes(expected)) {
    failures.push(`the plan turn said ${said.slice(0, 300)}, not ${expected}`)
    return
  }
  const calls = (view?.tools ?? []).filter(
    (tool) =>
      tool.executionId === turn.executionId &&
      tool.mcp?.server === "nessa-agents" &&
      tool.mcp.tool === "update_plan",
  )
  const statuses = calls.map((tool) => tool.status).join(",")
  if (statuses !== "completed,failed,completed")
    failures.push(
      `the gateway's view holds update_plan calls ${statuses}, not completed,failed,completed`,
    )
  const shown = view?.plan
  const shownStatuses = (shown?.steps ?? []).map((each) => each.status).join(",")
  if (shownStatuses !== "done,skipped,pending")
    failures.push(`the gateway's view plan is ${shownStatuses}, not done,skipped,pending`)
  if (shown && !shown.version.startsWith(`${turn.executionId}/`))
    failures.push(`the gateway's view plan ${shown.version} is not from the plan turn`)
  const until = (locator, state = "visible") =>
    locator
      .waitFor({ state, timeout: 15_000 })
      .then(() => true)
      .catch(() => false)
  const pane = page.locator(css.focusedPane)
  const tray = pane.locator("[data-workspace-tray]")
  const pill = tray.locator(
    '[data-slot="tray-item"][data-value="plan"] [data-slot="tray-pill"]',
  )
  if (!(await until(pill))) {
    failures.push("no plan pill shows above the composer after update_plan")
    return
  }
  const pillText = async () => (await pill.innerText()).replace(/\s+/g, " ").trim()
  const settledBy = Date.now() + 15_000
  let label = await pillText()
  while (label !== "Plan 2/3" && Date.now() < settledBy) {
    await page.waitForTimeout(100)
    label = await pillText()
  }
  if (label !== "Plan 2/3")
    failures.push(`the plan pill reads ${JSON.stringify(label)}, not "Plan 2/3"`)
  for (const call of calls)
    if (
      (await pane.locator(selectorFor.completedTranscriptStepFor(call.toolId)).count()) >
      0
    )
      failures.push(`the transcript shows the update_plan call ${call.toolId} as a step`)
  if (
    (await tray
      .locator('[data-slot="composer-tray-trailing"] .workspace-jump')
      .count()) !== 1
  )
    failures.push("the way back to the latest is not at the tray row's right end")

  await pill.click()
  const panel = tray.getByRole("dialog", { name: "Plan" })
  if (!(await until(panel))) {
    failures.push("the plan pill opened no panel")
    return
  }
  const rows = panel.locator('[data-slot="plan-step"]')
  const statusesShown = await rows.evaluateAll((each) =>
    each.map((row) => row.getAttribute("data-status")).join(","),
  )
  if (statusesShown !== "done,skipped,pending")
    failures.push(`the plan panel shows ${statusesShown}, not done,skipped,pending`)
  const skipped = panel.locator('[data-slot="plan-step"][data-status="skipped"]')
  if (!(await skipped.innerText()).includes("The test already names it"))
    failures.push("the skipped step does not carry its note")
  await page.keyboard.press("Escape")
  if (!(await until(panel, "detached"))) failures.push("Escape left the plan panel open")
  if (!(await pill.evaluate((node) => node === document.activeElement)))
    failures.push("closing the plan panel did not give focus back to its pill")

  await pill.hover()
  await tray
    .locator('[data-slot="tray-item"][data-value="plan"] [data-slot="tray-remove"]')
    .click()
  if (!(await until(pill, "detached"))) {
    failures.push("the plan pill's × did not take it off the tray")
    return
  }
  if (!(await until(tray, "hidden")))
    failures.push(
      "the tray leaves an empty band above the composer once its last pill is removed",
    )
  log(`plan pill removed in ${run.main.id}`)

  const otherId = randomUUID()
  await run.client.conversation.create({
    conversationId: otherId,
    agent: run.stack.agent,
  })
  run.checked.push(otherId)
  const other = prompt(run, STRESS.reply, step, " plan-away")
  await run.client.conversation.submit(run.client.conversation.prepare(otherId, other))
  await settled(run, otherId, new Set(), other, "completed", failures)
  await openStressConversation(page, otherId, await titleOf(run, otherId))
  await openStressConversation(page, run.main.id, run.main.title)
  if (!(await until(pill)))
    failures.push("the plan pill did not come back after leaving the chat and returning")
  else log(`plan pill back in ${run.main.id}`)
}
