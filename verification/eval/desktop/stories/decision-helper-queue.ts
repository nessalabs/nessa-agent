import assert from "node:assert/strict"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { isEnded, STEP_MS } from "../../turns/turns.ts"
import {
  type AskArguments,
  askOf,
  askOwnerTurn,
  closeDecisions,
  DECISIONS_ENTRY,
  learnPrompt,
  newProjectChat,
  openDecisions,
  openProject,
  openScreenedProject,
  outcomeOf,
  PROJECT,
  readContextStep,
  sayAndWait,
  sayInChat,
  SCREEN_PROMPT,
  screenedAskIds,
  screeningTurn,
  screenStep,
  toolCalls,
  toolResult,
  toolStep,
  waitForHelperTurn,
  waitForShownAsk,
} from "../steps/decision-helper.ts"

const REFUND = {
  question: "Delay refund webhook retries by 5 minutes?",
  choices: [
    { label: "Delay 5m", consequence: "Smooths bursts.", undo: "easy" },
    { label: "Retry now", consequence: "Immediate.", undo: "easy" },
  ],
  recommended: 0,
  reason: "Smooths load.",
  assumptions: [{ text: "A refund can wait 5 minutes.", basis: "guess" }],
} as const satisfies AskArguments

const FAILOVER = {
  question: "Fail over Stripe webhooks to the secondary region?",
  choices: [
    { label: "Fail over now", consequence: "Cuts over traffic.", undo: "costly" },
    { label: "Stay primary", consequence: "Waits for recovery.", undo: "easy" },
  ],
  recommended: 0,
  reason: "The primary region has 40% errors.",
} as const satisfies AskArguments

const LINT = {
  question: "Fix the clippy warning in billing.rs?",
  choices: [
    { label: "Fix it", consequence: "Clean build.", undo: "easy" },
    { label: "Leave it", consequence: "Keeps the warning.", undo: "easy" },
  ],
  recommended: 0,
  reason: "Trivial fix.",
} as const satisfies AskArguments

const BATCH = {
  question: "Keep webhook batch size at 50?",
  choices: [
    { label: "Keep 50", consequence: "Matches the limit.", undo: "easy" },
    { label: "Raise to 100", consequence: "Faster drain.", undo: "easy" },
  ],
  recommended: 0,
  reason: "Safe default.",
} as const satisfies AskArguments

const HEADERS = {
  question: "Keep CSV export headers lowercase?",
  choices: [
    { label: "Lowercase", consequence: "Matches API keys.", undo: "easy" },
    { label: "Title case", consequence: "Friendlier in Excel.", undo: "easy" },
  ],
  recommended: 0,
  reason: "Matches the API schema.",
} as const satisfies AskArguments

const RULE_QUESTION = "Refunds can wait five minutes during peak load"
const LINT_REASON = "Already covered: fix touched clippy warnings directly."
const FAILOVER_WHY = "Affects live billing failover."

async function queueRows(view: Locator): Promise<Readonly<Record<string, string[]>>> {
  const rows = await view.locator(".decisions-view-list > *").evaluateAll((nodes) =>
    nodes.map((node) => ({
      label: node.classList.contains("decisions-view-list-label")
        ? (node.textContent ?? "")
        : undefined,
      askId:
        node.getAttribute("data-decisions-row") ??
        node.getAttribute("data-decisions-helper-returned") ??
        undefined,
    })),
  )
  const groups: Record<string, string[]> = {}
  let group = ""
  for (const { label, askId } of rows) {
    if (label !== undefined) groups[(group = label)] = []
    else if (askId !== undefined) (groups[group] ??= []).push(askId)
  }
  return groups
}

export default story(
  {
    rule: "DHLP-002",
    scenario: "queue-groups-and-unscreened-kinds",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "world.window.chromium",
      "world.window.host",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const claude = world.agent("claude")
    const { projectId } = await openScreenedProject(client, { coordinator: true })

    const window = await people.owner.window("chromium", { host: "desktop" })
    const page = window.page
    try {
      await openProject(page)

      const refundChat = await newProjectChat(client, codex, projectId, abort)
      await claude.queueTurn(
        screeningTurn([
          readContextStep(refundChat),
          screenStep(
            { verdict: "return", returnReason: "The agent can decide." },
            "tried",
          ),
          screenStep({
            verdict: "surface",
            stakes: "medium",
            whyYou: "Needs your word on the refund assumption.",
          }),
          { do: "end" },
        ]),
      )
      await codex.queueTurn(askOwnerTurn(REFUND))
      await sayAndWait(client, page, refundChat, "ask about refund delay", abort)
      const refund = await waitForShownAsk(client, refundChat, abort)
      const refundTurn = await waitForHelperTurn(claude, SCREEN_PROMPT, abort)
      assert.deepEqual(
        toolCalls(refundTurn.frames)
          .filter((each) => each.title === "decision_screen")
          .map((each) => (JSON.parse(each.output) as { status: string }).status),
        ["not_allowed", "surfaced"],
        "with sending back off, a return is refused and the ask stays screened",
      )

      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Delaying."] }, { do: "end" }],
      })
      await page
        .locator('[data-chat-ask] .ask-card-option[aria-disabled="false"]')
        .first()
        .waitFor({ state: "visible", timeout: STEP_MS })
      await sayAndWait(client, page, refundChat, "Delay 5m", abort)
      assert.equal((await outcomeOf(client, refundChat, refund.askId))?.settledBy, "pill")
      await waitForHelperTurn(claude, learnPrompt(refund.askId), abort)

      const asked = await client.projects.changeRule({
        projectId,
        action: "ask_question",
        text: RULE_QUESTION,
        source: {
          kind: "confirmed_assumption",
          label: "From a settled guess",
          askId: refund.askId,
          assumption: 0,
        },
      })
      const rule = (await client.sessions.list()).items.find(
        (each) => each.ask?.askId === asked.askId,
      )?.ask
      assert.ok(rule, "the rule question is asked")
      assert.equal(rule.kind, "rule")
      assert.equal(rule.shownAtMs, rule.askedAtMs, "a rule question is shown at once")
      assert.equal(rule.screeningDeadlineMs, undefined)

      const accessChat = await newProjectChat(client, codex, projectId, abort)
      await codex.queueTurn({
        steps: [
          toolStep(
            "request_access",
            { access: "auto", reason: "Run the integration tests without prompts." },
            { save: "asked" },
          ),
          { do: "text", chunks: ["Waiting on access."] },
          { do: "end" },
        ],
      })
      await sayAndWait(client, page, accessChat, "request access", abort)
      const access = await askOf(client, accessChat)
      assert.ok(access?.access, "the access request is asked")
      assert.equal(
        access.shownAtMs,
        access.askedAtMs,
        "an access request is shown at once",
      )
      assert.equal(access.screeningDeadlineMs, undefined)

      const settings = await openDecisions(page)
      await settings
        .locator('[data-decisions-place="overview"]')
        .click({ timeout: STEP_MS })
      await settings
        .locator("[data-decisions-projects]")
        .getByRole("button", { name: PROJECT, exact: true })
        .click({ timeout: STEP_MS })
      await settings.locator("[data-decisions-helper-open]").click({ timeout: STEP_MS })
      await settings
        .getByRole("heading", { name: "Decision helper", exact: true })
        .waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(
        await settings
          .locator("[data-decisions-helper-easy]")
          .getAttribute("data-decisions-helper-easy"),
        "wait",
        "the helper answers for nobody until they choose it",
      )
      await settings
        .locator('[data-decisions-helper-line="asks"]')
        .click({ timeout: STEP_MS })
      const sendBack = settings.locator('[data-decisions-helper-setting="sendBack"]')
      assert.equal(await sendBack.getAttribute("aria-checked"), "false")
      await sendBack.click({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await client.sessions.getDecisionOverview({ projectId })).helper.own?.sendBack,
        (on) => on === true,
        abort,
        "the gateway to keep the sending back setting",
      )
      await waitFor(
        () => sendBack.getAttribute("aria-checked"),
        (checked) => checked === "true",
        abort,
        "the sending back switch to show on",
      )
      await closeDecisions(settings)

      const failoverChat = await newProjectChat(client, codex, projectId, abort)
      let from = (await claude.frames()).length
      await claude.queueTurn(
        screeningTurn([
          readContextStep(failoverChat),
          screenStep({ verdict: "surface", stakes: "high", whyYou: FAILOVER_WHY }),
          { do: "end" },
        ]),
      )
      await codex.queueTurn(askOwnerTurn(FAILOVER))
      await sayAndWait(client, page, failoverChat, "ask about failover", abort)
      const failover = await waitForShownAsk(client, failoverChat, abort)
      await waitForHelperTurn(claude, SCREEN_PROMPT, abort, from)

      const lintChat = await newProjectChat(client, codex, projectId, abort)
      from = (await claude.frames()).length
      await claude.queueTurn(
        screeningTurn([
          readContextStep(lintChat),
          screenStep({ verdict: "return", returnReason: LINT_REASON }),
          { do: "end" },
        ]),
      )
      await codex.queueTurn(askOwnerTurn(LINT))
      await sayAndWait(client, page, lintChat, "ask about the lint", abort)
      const lintTurn = await waitForHelperTurn(claude, SCREEN_PROMPT, abort, from)
      assert.equal(
        toolResult(toolCalls(lintTurn.frames), "decision_screen").status,
        "returned",
        "the switch in the window lets the helper send an ask back",
      )
      const lintDecision = async () =>
        (await client.sessions.listDecisions({ sessionId: lintChat })).items.find(
          (each) => each.outcome?.state === "returned",
        )
      const lint = await lintDecision()
      assert.ok(lint)
      assert.equal(lint.outcome?.settledBy, "helper")
      assert.equal(lint.canShowAnyway, true)
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: lintChat })).messages.find((each) =>
            each.userText.includes(`[Decision helper] ${LINT_REASON}`),
          )?.status,
        isEnded,
        abort,
        "the asking agent to take the helper's answer",
      )
      await waitForHelperTurn(claude, learnPrompt(lint.ask.askId), abort)

      const batchChat = await newProjectChat(client, codex, projectId, abort)
      from = (await claude.frames()).length
      await claude.queueTurn(screeningTurn([readContextStep(batchChat), { do: "hang" }]))
      await codex.queueTurn(askOwnerTurn(BATCH))
      const entry = page.locator(DECISIONS_ENTRY)
      const counted = await entry.getAttribute("aria-label")
      await sayAndWait(client, page, batchChat, "ask about batch size", abort)
      await page
        .locator("[data-owner-ask][data-owner-ask-screening]")
        .filter({ hasText: "Screening…" })
        .waitFor({ state: "visible", timeout: STEP_MS })
      const batch = await askOf(client, batchChat)
      assert.ok(batch)
      assert.equal(
        batch.shownAtMs,
        undefined,
        "the chat shows the ask while it is screened",
      )
      assert.equal(
        await entry.getAttribute("aria-label"),
        counted,
        "the Decisions count leaves out the ask being screened",
      )
      await waitFor(
        async () => toolCalls((await claude.frames()).slice(from)),
        (calls) =>
          calls.some(
            (each) =>
              each.title === "helper_read_project_context" && each.status === "completed",
          ),
        abort,
        "the helper to be reading the project",
      )
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Keeping 50."] }, { do: "end" }],
      })
      await sayAndWait(client, page, batchChat, "Keep 50", abort)
      const settled = await outcomeOf(client, batchChat, batch.askId)
      assert.equal(settled?.state, "decided")
      assert.equal(settled?.settledBy, "session")
      assert.equal(settled?.choice, 0)
      const stopped = await waitForHelperTurn(claude, SCREEN_PROMPT, abort, from)
      assert.equal(
        toolCalls(stopped.frames).some((each) => each.title === "decision_screen"),
        false,
        "the chat reply stops the helper before it gives a verdict",
      )
      assert.deepEqual(await outcomeOf(client, batchChat, batch.askId), settled)
      await waitForHelperTurn(claude, learnPrompt(batch.askId), abort)

      const headersChat = await newProjectChat(client, codex, projectId, abort)
      from = (await claude.frames()).length
      await claude.queueTurn(
        screeningTurn([
          readContextStep(headersChat),
          screenStep({
            verdict: "surface",
            stakes: "low",
            whyYou: "A matter of taste.",
          }),
          { do: "end" },
        ]),
      )
      await codex.queueTurn(askOwnerTurn(HEADERS, [{ do: "hang" }]))
      await sayInChat(client, page, headersChat, "ask about csv headers")
      const headers = await waitForShownAsk(client, headersChat, abort)
      await waitForHelperTurn(claude, SCREEN_PROMPT, abort, from)

      const view = await openDecisions(page)
      await view
        .locator(`[data-decisions-row="${headers.askId}"]`)
        .waitFor({ state: "visible", timeout: STEP_MS })
      await view
        .locator(`[data-decisions-helper-returned="${lint.ask.askId}"]`)
        .waitFor({ state: "visible", timeout: STEP_MS })
      const groups = await queueRows(view)
      assert.deepEqual(
        Object.entries(groups),
        [
          ["Waiting on you", [failover.askId]],
          ["Rule questions", [rule.askId]],
          ["Not urgent", [headers.askId]],
          ["Decided", []],
          ["Sent back by the helper", [lint.ask.askId]],
        ],
        "each ask is in its own group, and the access request in none",
      )
      assert.deepEqual(
        await view
          .locator("[data-decisions-answered] .decisions-view-row-q")
          .allInnerTexts(),
        [REFUND.question],
        "what was answered on the message box is listed as decided",
      )

      await view
        .locator(`[data-decisions-row="${failover.askId}"]`)
        .click({ timeout: STEP_MS })
      const brief = view.locator(`[data-decisions-brief="${failover.askId}"]`)
      await brief.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(
        await brief.locator("[data-decisions-why-you]").innerText(),
        `High stakes · ${FAILOVER_WHY}`,
      )

      const returned = view.locator(
        `[data-decisions-helper-returned="${lint.ask.askId}"]`,
      )
      assert.ok((await returned.innerText()).includes(LINT_REASON))
      await returned
        .getByRole("button", { name: `Show me anyway: ${LINT.question}`, exact: true })
        .click({ timeout: STEP_MS })
      await returned.waitFor({ state: "detached", timeout: STEP_MS })
      const reopened = view
        .locator("[data-decisions-row]")
        .filter({ hasText: LINT.question })
      await reopened.waitFor({ state: "visible", timeout: STEP_MS })
      const shown = await waitForShownAsk(client, lintChat, abort)
      assert.equal(shown.question, LINT.question)
      assert.equal(
        shown.shownAtMs,
        shown.askedAtMs,
        "it is shown without a second screening",
      )
      const after = await queueRows(view)
      assert.deepEqual(
        [...(after["Waiting on you"] ?? [])].sort(),
        [failover.askId, shown.askId].sort(),
        "the ask the person asked for now waits on them",
      )
      assert.equal(after["Sent back by the helper"], undefined)
      assert.equal((await lintDecision())?.canShowAnyway, undefined)
      await reopened.click({ timeout: STEP_MS })
      await view
        .locator(`[data-decisions-decide="${shown.askId}"] [data-decisions-send]`)
        .waitFor({ state: "visible", timeout: STEP_MS })

      assert.deepEqual(
        screenedAskIds(await claude.frames()),
        [refund.askId, failover.askId, lint.ask.askId, batch.askId, headers.askId],
        "each decision is screened once, and no access request or rule question ever is",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
