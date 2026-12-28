import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { isEnded, STEP_MS } from "../../turns/turns.ts"
import {
  type AskArguments,
  askOwnerTurn,
  closeDecisions,
  learnPrompt,
  newProjectChat,
  openDecisions,
  openProject,
  openScreenedProject,
  outcomeOf,
  PROJECT,
  readContextStep,
  sayAndWait,
  SCREEN_PROMPT,
  screeningTurn,
  screenStep,
  toolCalls,
  waitForHelperTurn,
  waitForShownAsk,
} from "../steps/decision-helper.ts"

const HEADERS = {
  question: "Keep CSV export headers lowercase?",
  choices: [
    { label: "Lowercase", consequence: "Matches API keys.", undo: "easy" },
    { label: "Title case", consequence: "Friendlier in Excel.", undo: "easy" },
  ],
  recommended: 0,
  reason: "Matches the API schema.",
} as const satisfies AskArguments

const LINT = {
  question: "Fix the clippy warning in billing.rs?",
  choices: [
    { label: "Fix it", consequence: "Clean build.", undo: "easy" },
    { label: "Drop the lint", consequence: "Hides it everywhere.", undo: "costly" },
  ],
  recommended: 0,
  reason: "Trivial fix.",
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

const REASON = "The project fixes warnings it touches."
const ANSWER = `Fix it. Answered for me by my decision helper: ${REASON}`
const PLAN = "leave billing.rs alone this week"
const SENT = `Change of plan: ${PLAN}\n\nAbout “${LINT.question}”, answered “Fix it”.`

export default story(
  {
    rule: "DHLP-011",
    scenario: "helper-answers-an-easy-choice",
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
    const statuses = (frames: Parameters<typeof toolCalls>[0]) =>
      toolCalls(frames)
        .filter((each) => each.title === "decision_screen")
        .map((each) => (JSON.parse(each.output) as { status: string }).status)
    try {
      await openProject(page)

      const headersChat = await newProjectChat(client, codex, projectId, abort)
      await claude.queueTurn(
        screeningTurn([
          readContextStep(headersChat),
          screenStep({ verdict: "answer", choice: 0, answerReason: REASON }, "tried"),
          screenStep({ verdict: "surface", stakes: "low", whyYou: "A matter of taste." }),
          { do: "end" },
        ]),
      )
      await codex.queueTurn(askOwnerTurn(HEADERS))
      await sayAndWait(client, page, headersChat, "ask about csv headers", abort)
      const headers = await waitForShownAsk(client, headersChat, abort)
      const refused = await waitForHelperTurn(claude, SCREEN_PROMPT, abort)
      assert.deepEqual(
        statuses(refused.frames),
        ["not_allowed", "surfaced"],
        "until the person chooses it, the helper answers nothing",
      )
      assert.equal(await outcomeOf(client, headersChat, headers.askId), undefined)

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
        .locator('[data-decisions-helper-line="easy"]')
        .click({ timeout: STEP_MS })
      const easy = settings.locator("[data-decisions-helper-easy]")
      await easy.click({ timeout: STEP_MS })
      await page
        .getByRole("menuitemradio", { name: "Helper answers", exact: true })
        .click({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await client.sessions.getDecisionHelper({ projectId })).own?.easyChoices,
        (level) => level === "helper",
        abort,
        "the gateway to keep who settles easy choices",
      )
      await closeDecisions(settings)

      const lintChat = await newProjectChat(client, codex, projectId, abort)
      let from = (await claude.frames()).length
      await claude.queueTurn(
        screeningTurn([
          readContextStep(lintChat),
          screenStep({ verdict: "answer", choice: 1, answerReason: REASON }, "costly"),
          screenStep({ verdict: "answer", choice: 0, answerReason: REASON }),
          { do: "end" },
        ]),
      )
      await codex.queueTurn(askOwnerTurn(LINT))
      await sayAndWait(client, page, lintChat, "ask about the lint", abort)
      const screened = await waitForHelperTurn(claude, SCREEN_PROMPT, abort, from)
      assert.deepEqual(
        statuses(screened.frames),
        ["not_allowed", "answered"],
        "the helper answers with the easy choice and not with the costly one",
      )
      const lint = (
        await client.sessions.listDecisions({ sessionId: lintChat })
      ).items.find((each) => each.ask.question === LINT.question)
      assert.ok(lint)
      assert.equal(lint.outcome?.settledBy, "helper")
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: lintChat })).messages.find(
            (each) => each.userText === ANSWER,
          )?.status,
        isEnded,
        abort,
        "the asking agent to take the helper's answer",
      )
      await waitForHelperTurn(claude, learnPrompt(lint.ask.askId), abort)

      from = (await claude.frames()).length
      await claude.queueTurn(
        screeningTurn([
          readContextStep(lintChat),
          screenStep({ verdict: "answer", choice: 0, answerReason: REASON }, "costly"),
          screenStep({ verdict: "surface", stakes: "high", whyYou: "Live billing." }),
          { do: "end" },
        ]),
      )
      await codex.queueTurn(askOwnerTurn(FAILOVER))
      await sayAndWait(client, page, lintChat, "ask about failover", abort)
      const failover = await waitForShownAsk(client, lintChat, abort)
      assert.equal(failover.question, FAILOVER.question)
      const costly = await waitForHelperTurn(claude, SCREEN_PROMPT, abort, from)
      assert.deepEqual(
        statuses(costly.frames),
        ["not_allowed", "surfaced"],
        "a choice that is hard to undo is never the helper's to take",
      )

      const view = await openDecisions(page)
      const answered = view.locator(
        `[data-decisions-helper-answered="${lint.ask.askId}"]`,
      )
      await answered.waitFor({ state: "visible", timeout: STEP_MS })
      const row = await answered.innerText()
      assert.ok(row.includes("Fix it") && row.includes(REASON), row)
      await answered
        .getByRole("button", { name: `Change: ${LINT.question}`, exact: true })
        .click({ timeout: STEP_MS })
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Leaving it."] }, { do: "end" }],
      })
      await answered.locator("[data-decisions-change-input]").fill(PLAN)
      await answered
        .getByRole("button", { name: "Send the change", exact: true })
        .click({ timeout: STEP_MS })
      await answered.waitFor({ state: "detached", timeout: STEP_MS })
      await view
        .locator("[data-decisions-helper-changed]")
        .waitFor({ state: "visible", timeout: STEP_MS })
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: lintChat })).messages.find(
            (each) => each.userText === SENT,
          )?.status,
        isEnded,
        abort,
        "the agent to take the change of plan",
      )

      const kept = (await client.sessions.listSettledDecisions({ projectId })).items.find(
        (each) => each.askId === lint.ask.askId,
      )
      assert.equal(kept?.helperReason, REASON)
      assert.deepEqual(
        kept?.changes.map((each) => each.text),
        [SENT],
        "the change is kept once, on the decision it follows",
      )
      assert.deepEqual(kept?.outcome, lint.outcome, "the decision is settled once")
      assert.equal(
        await outcomeOf(client, lintChat, failover.askId),
        undefined,
        "the change does not answer the question that is waiting",
      )
      await view
        .locator(`[data-decisions-row="${failover.askId}"]`)
        .waitFor({ state: "visible", timeout: STEP_MS })
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
