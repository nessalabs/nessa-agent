import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, waitForTurn } from "../../turns/turns.ts"
import {
  askOf,
  askOwnerTurn,
  closeDecisions,
  helperPrompts,
  learnPrompt,
  newProjectChat,
  openDecisions,
  openProject,
  openScreenedProject,
  outcomeOf,
  readContextStep,
  SCREEN_PROMPT,
  sayAndWait,
  screeningTurn,
  screenStep,
  toolCalls,
  toolResult,
  toolStep,
  waitForHelperTurn,
  waitForShownAsk,
} from "../steps/decision-helper.ts"

const RELEASE = {
  question: "Release the billing migration on Monday or Friday?",
  choices: [
    { label: "Ship Monday", consequence: "Full team available.", undo: "easy" },
    { label: "Ship Friday", consequence: "Ships before the weekend.", undo: "costly" },
  ],
  recommended: 0,
  reason: "Safer rollback window.",
} as const

const HEADERS = {
  question: "Keep CSV export headers lowercase?",
  choices: [
    { label: "Lowercase", consequence: "Matches API keys.", undo: "easy" },
    { label: "Title case", consequence: "Friendlier in Excel.", undo: "easy" },
  ],
  recommended: 0,
  reason: "Matches the API schema.",
} as const

const NOTE = "Prefers Monday releases for billing migrations."
const INVENTED_NOTE_ID = "note-the-helper-made-up"

export default story(
  {
    rule: "DHLP-004",
    scenario: "settle-takeback-confirm-learns-once",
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
    const { projectId } = await openScreenedProject(client, { coordinator: false })
    const conversationId = await newProjectChat(client, codex, projectId, abort)
    const learnedFrom = async (askId: string) =>
      helperPrompts(await claude.frames(), learnPrompt(askId)).length

    const window = await people.owner.window("chromium", { host: "desktop" })
    const page = window.page
    try {
      await openProject(page)
      await claude.queueTurn(
        screeningTurn([
          readContextStep(conversationId),
          screenStep({
            verdict: "surface",
            stakes: "medium",
            whyYou: "Release timing is yours to set.",
            prediction: { option: 0, confidence: 0.85 },
          }),
          { do: "end" },
        ]),
      )
      await codex.queueTurn(askOwnerTurn(RELEASE))
      await sayAndWait(client, page, conversationId, "ask about release timing", abort)
      const { askId } = await waitForShownAsk(client, conversationId, abort)
      await waitForHelperTurn(claude, SCREEN_PROMPT, abort)

      const queue = await openDecisions(page)
      const release = queue.locator(`[data-decisions-decide="${askId}"]`)
      await release.waitFor({ state: "visible", timeout: STEP_MS })
      await release
        .locator('[data-decisions-choice="Ship Friday"]')
        .click({ timeout: STEP_MS })
      await release.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      const held = release.locator("[data-decisions-held]")
      await held.waitFor({ state: "visible", timeout: STEP_MS })
      assert.match(await held.innerText(), /Ship Friday/)
      await release.locator("[data-decisions-undo]").click({ timeout: STEP_MS })
      await held.waitFor({ state: "detached", timeout: STEP_MS })

      assert.equal((await askOf(client, conversationId))?.askId, askId)
      assert.equal(
        await outcomeOf(client, conversationId, askId),
        undefined,
        "an answer taken back decides nothing",
      )
      assert.equal(await learnedFrom(askId), 0, "an answer taken back teaches nothing")

      const seen = new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await claude.queueTurn({
        when: learnPrompt(askId),
        steps: [
          toolStep(
            "helper_notes_edit",
            {
              action: "upsert",
              noteId: INVENTED_NOTE_ID,
              text: NOTE,
              source: "From your decisions",
              sourceAskId: askId,
            },
            { save: "noted" },
          ),
          { do: "end" },
        ],
      })
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Scheduled for Monday."] }, { do: "end" }],
      })
      await release
        .locator('[data-decisions-choice="Ship Monday"]')
        .click({ timeout: STEP_MS })
      await release.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      await waitForTurn(
        client,
        conversationId,
        seen,
        "Ship Monday",
        abort,
        "the second answer to reach the agent",
      )
      const outcome = await outcomeOf(client, conversationId, askId)
      assert.equal(outcome?.state, "decided")
      assert.equal(outcome?.choice, 0)
      assert.equal(outcome?.settledBy, "pill")

      const learned = await waitForHelperTurn(claude, learnPrompt(askId), abort)
      const learnedOutcome =
        /<untrusted_outcome>\n([\s\S]*?)\n<\/untrusted_outcome>/.exec(learned.prompt)?.[1]
      assert.ok(learnedOutcome, "the learn turn carries the decision as untrusted data")
      assert.equal(
        (JSON.parse(learnedOutcome) as { outcome: { choice?: number } }).outcome.choice,
        0,
        "the helper learns from the answer that was sent, not the one taken back",
      )
      const { id: noteId } = toolResult(toolCalls(learned.frames), "helper_notes_edit")
        .note as { readonly id: string }
      assert.notEqual(noteId, INVENTED_NOTE_ID, "the gateway names a new note itself")

      await closeDecisions(queue)
      const secondConversation = await newProjectChat(client, codex, projectId, abort)
      await claude.queueTurn(
        screeningTurn([
          readContextStep(secondConversation),
          screenStep({
            verdict: "surface",
            stakes: "low",
            whyYou: "A matter of taste.",
          }),
          { do: "end" },
        ]),
      )
      await codex.queueTurn(askOwnerTurn(HEADERS))
      await sayAndWait(client, page, secondConversation, "ask about csv headers", abort)
      const second = await waitForShownAsk(client, secondConversation, abort)

      const view = await openDecisions(page)
      const headers = view.locator(`[data-decisions-decide="${second.askId}"]`)
      await headers.waitFor({ state: "visible", timeout: STEP_MS })
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Keeping lowercase."] }, { do: "end" }],
      })
      await headers
        .locator('[data-decisions-choice="Lowercase"]')
        .click({ timeout: STEP_MS })
      await headers.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      await waitForHelperTurn(claude, learnPrompt(second.askId), abort)
      assert.equal(
        await learnedFrom(askId),
        1,
        "answer, take back, answer again teaches the helper exactly once",
      )
      assert.equal(await learnedFrom(second.askId), 1)
      const answers = (await client.sessions.get({ sessionId: conversationId })).messages
        .map((each) => each.userText)
        .filter((text) => text.includes("Ship "))
      assert.deepEqual(
        answers,
        ["Ship Monday"],
        "the agent got the second answer only, never the one taken back",
      )

      await view.locator('[data-decisions-place="overview"]').click({ timeout: STEP_MS })
      const overview = view.locator('[data-decisions-overview="all"]')
      await overview.waitFor({ state: "visible", timeout: STEP_MS })
      await waitFor(
        () => overview.locator("[data-decisions-agreement]").innerText(),
        (text) => text === "Guessed your choice in 1 of 1 decision",
        abort,
        "Overview to count the guess that was right",
      )
      await overview.locator("[data-decisions-helper-open]").click({ timeout: STEP_MS })
      await overview
        .locator('[data-decisions-helper-line="notes"]')
        .click({ timeout: STEP_MS })
      const forget = overview.locator("[data-decisions-note-delete]")
      const note = overview.locator("[data-decisions-notes] li")
      await note.first().waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(await note.count(), 1, "one decision leaves one note")
      assert.match(await note.innerText(), new RegExp(NOTE.replace(".", "\\.")))
      assert.match(await note.innerText(), /payments · From your decisions/)
      assert.match(
        (await forget.getAttribute("data-decisions-note-delete")) ?? "",
        new RegExp(`${noteId}$`),
      )
      await forget.click({ timeout: STEP_MS })
      await note.waitFor({ state: "detached", timeout: STEP_MS })
      await overview
        .getByText("Nothing yet", { exact: true })
        .waitFor({ state: "visible", timeout: STEP_MS })
      assert.deepEqual(
        (await client.sessions.getDecisionOverview({ projectId })).notes,
        [],
        "the gateway forgot the note",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
