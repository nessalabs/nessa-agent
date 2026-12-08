import {
  PROVIDER_REVIEW,
  SAYS,
  STRESS,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  CODEX_REVIEW,
  OPENCODE_REVIEW,
  PROVIDER_TOOL,
} from "../../../../scripts/mcp-test-server/scenarios/stress/turns.mjs"
import {
  OPENCODE_RESOURCE,
  OPENCODE_RESOURCE_TEXT,
} from "../../../../scripts/mcp-test-server/scripted-scenario.mjs"
import { SERVER } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { composerControls, css, keys, selectorFor } from "../lib/selectors.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { join } from "node:path"
import {
  openStressConversation,
  selectStressModel,
  selectedStressConversation,
} from "../lib/stress-conversation.mjs"
import { rmSync, writeFileSync } from "node:fs"
import {
  INSTANCE,
  answerCard,
  dock,
  expectShown,
  prompt,
  send,
  settled,
  titleOf,
  untilTurn,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "providerConversations",
  default: 1,
  what: "new conversations per scripted provider, through first reply, tool settlement and cold reopen",
  after: 240,
  make: (knobs, { agent }) =>
    Array.from({ length: knobs.providerConversations }, () => ({
      kind: "providerConversation",
      agent,
    })),
}

export default async function providerConversationStep(run, step, failures) {
  const { page } = run
  const model = catalog.models.find((row) => row.modelId === run.stack.profile.model)
  const firstText = prompt(
    run,
    STRESS.providerStart,
    step,
    ` ${step.agent} ${run.engine}`,
  )
  await page.keyboard.press(keys.newSession)
  const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
  const field = home.locator(css.field)
  await field.waitFor({ timeout: 15_000 })
  const picker = home.locator(css.modelChip)
  await picker.focus()
  await selectStressModel(page, picker, model.displayName)
  await page.locator(css.modelPicker).waitFor({ state: "hidden", timeout: 10_000 })
  if (
    !(await waitFor(
      () => picker.evaluate((button) => button === document.activeElement),
      10_000,
    ))
  ) {
    failures.push("the model picker did not return focus before the first send")
    return
  }
  await field.click()
  await field.fill(firstText)
  await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
  const id = await waitFor(() => selectedStressConversation(page, firstText), 30_000)
  if (!id) {
    failures.push("the first send did not create a visible conversation")
    return
  }
  run.checked.push(id)
  run.failureConversationId = id
  const { view: initial, turn: first } = await settled(
    run,
    id,
    new Set(),
    firstText,
    "completed",
    failures,
  )
  const firstReply = (first?.parts ?? []).map((part) => part.text ?? "").join("")
  const newPrefix = `${SAYS.providerSession}session/new `
  const sessionId = firstReply.startsWith(newPrefix)
    ? firstReply.slice(newPrefix.length)
    : ""
  if (
    !sessionId ||
    initial?.runtime?.model !== model.modelId ||
    initial.runtime.agent !== step.agent ||
    initial.approvalMode !== "ask"
  )
    failures.push(
      "the first reply did not establish a fresh native session on the selected model in Ask",
    )
  if (failures.length) return
  await expectShown(page, firstReply, failures)
  if (failures.length) return
  if (step.agent === "kiro") {
    await harnessAgentRuns(run, id, step, model, "first session", failures)
    if (failures.length) return
  }

  const action = prompt(run, STRESS.providerTool, step, ` ${run.engine}`)
  const seen = await send(run, id, action, failures)
  const opencode = step.agent === "opencode"
  const codex = step.agent === "codex"
  const reviewTitle = opencode ? OPENCODE_REVIEW : codex ? CODEX_REVIEW : PROVIDER_REVIEW
  const matches = (review, turn) =>
    review.executionId === turn?.executionId && review.title === reviewTitle
  const waiting = await untilTurn(
    run,
    id,
    { text: action },
    (turn, view) => view.permissions.some((review) => matches(review, turn)),
    30,
  )
  const review = waiting.view?.permissions.find((each) => matches(each, waiting.turn))
  if (!review) {
    failures.push("the tool request did not open a review on its execution")
    return
  }
  const reviewedToolId = review.toolId
  const asked = opencode || codex ? JSON.parse(review.argumentsJson ?? "null") : null
  if (
    codex &&
    !(
      review.toolName === "exec_command" &&
      asked?.command === "node --version" &&
      asked?.additionalPermissions?.network?.enabled === true
    )
  ) {
    failures.push("the Codex review did not carry the command and the access it asks for")
    return
  }
  if (
    opencode &&
    !(
      review.toolName === OPENCODE_REVIEW &&
      asked?.server === OPENCODE_RESOURCE.server &&
      asked?.uri === OPENCODE_RESOURCE.uri
    )
  ) {
    failures.push("the OpenCode review did not name the MCP server and resource")
    return
  }
  if (
    !(await answerCard(run, id, "allow", failures, reviewTitle, {
      review: review.review,
    }))
  )
    return
  const { view: before, turn: toolTurn } = await settled(
    run,
    id,
    seen,
    action,
    "completed",
    failures,
  )
  const done = before?.tools.filter(
    (tool) =>
      tool.executionId === toolTurn?.executionId &&
      tool.status === "completed" &&
      tool.toolId === reviewedToolId &&
      (opencode
        ? tool.details.includes(OPENCODE_RESOURCE_TEXT)
        : codex
          ? /\bv\d+\.\d+\.\d+\b/.test(tool.details)
          : tool.mcp?.server === SERVER && tool.mcp.tool === PROVIDER_TOOL),
  )
  const toolReply = (toolTurn?.parts ?? []).map((part) => part.text ?? "").join("")
  if (done?.length !== 1 || before.permissions.length !== 0) {
    failures.push("the action did not settle one matching tool and clear its reviews")
    return
  }
  const expectedToolReply = `${SAYS.providerTool}${sessionId}`
  if (toolReply !== expectedToolReply) {
    failures.push("the tool turn did not run on the original native session")
    return
  }
  const message = page
    .locator(css.focusedPane)
    .locator(selectorFor.transcriptMessageFrom("agent"))
    .filter({ hasText: expectedToolReply })
  const trace = message.locator(css.transcriptWorkToggle)
  if ((await trace.getAttribute("aria-expanded", { timeout: 10_000 })) !== "true")
    await trace.click({ timeout: 10_000 })
  const completed = message.locator(
    selectorFor.completedTranscriptStepFor(done[0].toolId),
  )
  if (!(await waitFor(() => completed.isVisible(), 10_000)))
    failures.push("the window did not show the completed tool in its own turn")
  if (failures.length) return

  await openStressConversation(page, run.main.id, run.main.title)
  await run.exclusive(() =>
    run.restartConsole.during(run.opened, async () => {
      const old = run.client
      run.restarts += 1
      await run.stack.gateway.restart("SIGTERM")
      old.close()
      run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
      await run.stack.vault.unlock()
      const readable = await run.restartConsole.readable(60_000)
      if (!readable) failures.push("the window did not reconnect after gateway restart")
      return readable
    }),
  )
  if (failures.length) return
  await openStressConversation(page, id, await titleOf(run, id))
  await expectShown(page, firstReply, failures)
  await expectShown(page, expectedToolReply, failures)
  if (failures.length) return

  const oldTurns = new Set(before.messages.map((turn) => turn.executionId))
  const text = prompt(run, STRESS.providerReopen, step, ` ${run.engine}`)
  await send(run, id, text, failures, oldTurns)
  const { view: after, turn: resumed } = await settled(
    run,
    id,
    oldTurns,
    text,
    "completed",
    failures,
  )
  const resumedReply = (resumed?.parts ?? []).map((part) => part.text ?? "").join("")
  const expected = `${SAYS.providerSession}session/resume ${sessionId}`
  if (resumedReply !== expected)
    failures.push("the reopened conversation did not resume the same native session")
  else await expectShown(page, expected, failures)
  if (
    after?.conversationId !== id ||
    after.runtime?.model !== model.modelId ||
    after.runtime.agent !== step.agent ||
    ![...oldTurns].every((old) =>
      after.messages.some((turn) => turn.executionId === old),
    ) ||
    oldTurns.has(resumed?.executionId)
  )
    failures.push(
      "the follow-up did not extend the same conversation and retained history",
    )
  if (!failures.length && step.agent === "kiro")
    await harnessAgentRuns(run, id, step, model, "resumed session", failures)
  if (!failures.length && step.agent === "kiro") {
    const other = catalog.models.find(
      (row) => row.provider === model.provider && row.modelId !== model.modelId,
    )
    await selectStressModel(page, dock(page).locator(css.modelChip), other.displayName)
    await harnessAgentRuns(run, id, step, other, "mid-chat change", failures)
    if (!failures.length) await kiroMovedElsewhere(run, id, step, other, failures)
  }
  if (!failures.length && run.evidence) {
    const chip = dock(page).locator(css.modelChip)
    await chip.click()
    await page.locator(css.modelPicker).waitFor({ timeout: 10_000 })
    await page.screenshot({
      path: join(run.evidence, `model-picker-${step.agent}-${run.engine}.png`),
    })
    await page.keyboard.press("Escape")
    await page.locator(css.modelPicker).waitFor({ state: "hidden", timeout: 10_000 })
  }
  if (!failures.length) await openStressConversation(page, run.main.id, run.main.title)
}

/** A text no other turn of the run has: the kind's phrase, the step and the seed. */
/**
 * The Kiro agent a conversation runs as is the one picked for it: Kiro's
 * session reports the agent it was moved to with `session/set_mode`, and the
 * conversation's runtime still names it.
 */
async function harnessAgentRuns(run, id, step, model, when, failures) {
  const text = prompt(run, STRESS.model, step, ` ${when}`)
  const seen = await send(run, id, text, failures)
  const { view, turn } = await settled(run, id, seen, text, "completed", failures)
  const reply = (turn?.parts ?? []).map((part) => part.text ?? "").join("")
  if (reply !== `${SAYS.model}${model.modelId}` || view?.runtime?.model !== model.modelId)
    failures.push(`the ${when} did not run as the picked Kiro agent ${model.modelId}`)
  else await expectShown(run.page, reply, failures)
}

/**
 * Kiro answers a mid-chat `session/set_mode` with `{}` after reporting it
 * moved the session to a third agent: the change is not applied, and once
 * Kiro behaves again the chat carries on as the agent it had.
 */
async function kiroMovedElsewhere(run, id, step, recorded, failures) {
  const third = catalog.models.find(
    (row) => row.provider === recorded.provider && row.modelId !== recorded.modelId,
  )
  const elsewhere = join(run.stack.refusals, `${run.stack.agent}.mode-elsewhere`)
  writeFileSync(elsewhere, "")
  let answer
  try {
    answer = await run.client.conversation.setModel(id, third.modelId).then(
      () => "applied",
      (error) => error.code ?? error.message,
    )
  } finally {
    rmSync(elsewhere, { force: true })
  }
  if (answer === "applied") {
    failures.push("a change Kiro reported moving elsewhere was answered as applied")
    return
  }
  const settledView = await waitFor(async () => {
    const view = await run.client.conversation.read(id).catch(() => null)
    return view && !view.modelChange ? view : null
  }, 60_000)
  if (settledView?.runtime?.model !== recorded.modelId) {
    failures.push(
      `after Kiro moved elsewhere the chat records ${settledView?.runtime?.model}, not ${recorded.modelId}`,
    )
    return
  }
  await harnessAgentRuns(run, id, step, recorded, "change Kiro moved elsewhere", failures)
}
