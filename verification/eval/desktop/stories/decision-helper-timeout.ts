import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat } from "../../turns/pages/chat.ts"
import { STEP_MS } from "../../turns/turns.ts"
import { reloadWhole } from "../pages/reload.ts"
import {
  askOf,
  askOwnerTurn,
  closeDecisions,
  DECISIONS_ENTRY,
  helperPrompts,
  newProjectChat,
  openDecisions,
  openProject,
  openScreenedProject,
  outcomeOf,
  sayInChat,
  SCREEN_PROMPT,
  screeningTurn,
  waitForShownAsk,
} from "../steps/decision-helper.ts"

const SCREENING_MS = 20_000
const LATEST_AFTER_DUE_MS = 5_000

const ASK = {
  question: "Switch billing webhooks to batch mode?",
  choices: [
    { label: "Batch mode", consequence: "Lower write load.", undo: "easy" },
    { label: "Keep single", consequence: "Lower latency.", undo: "easy" },
  ],
  recommended: 0,
  reason: "Reduces database contention.",
} as const

export default story(
  {
    rule: "DHLP-003",
    scenario: "screening-timeout-surfaces-ask",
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

    const window = await people.owner.window("chromium", { host: "desktop" })
    const page = window.page
    try {
      const entry = page.locator(DECISIONS_ENTRY)
      const waitingRow = page.locator(`${chat.needsYou} ${chat.row(conversationId)}`)
      await reloadWhole(page, abort)
      await openProject(page)
      await claude.queueTurn(screeningTurn([{ do: "hang" }]))
      await codex.queueTurn(askOwnerTurn(ASK))
      await sayInChat(client, page, conversationId, "ask about batch mode")

      const pill = page.locator("[data-owner-ask][data-owner-ask-screening]")
      await pill.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(
        (await pill.innerText()).replace(/\s+/g, " ").trim(),
        `${ASK.question} Screening…`,
      )
      assert.equal(
        await pill.locator("[data-owner-ask-decide]").count(),
        0,
        "the chat offers no Decide while the ask is screened",
      )

      const screening = await askOf(client, conversationId)
      assert.ok(screening)
      const { askId, askedAtMs } = screening
      const deadline = askedAtMs + SCREENING_MS
      assert.equal(await pill.getAttribute("data-owner-ask"), askId)
      assert.equal(screening.shownAtMs, undefined, "a screened ask is not shown yet")
      assert.equal(screening.screeningDeadlineMs, deadline)
      assert.equal(
        await entry.getAttribute("aria-label"),
        "Decisions",
        "the Decisions count leaves out an ask being screened",
      )
      assert.equal(
        await waitingRow.count(),
        0,
        "the chat is not listed under Needs you while its ask is screened",
      )

      const view = await openDecisions(page)
      await view
        .locator('[data-decisions-screening="1"]')
        .waitFor({ state: "visible", timeout: STEP_MS })
      await view
        .locator("[data-decisions-empty]")
        .waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(await view.locator("[data-decisions-row]").count(), 0)
      assert.deepEqual(window.errors(), [])

      await waitFor(
        async () => helperPrompts(await claude.frames(), SCREEN_PROMPT).length,
        (prompts) => prompts === 1,
        abort,
        "the helper to take up the ask before the gateway restarts",
      )

      let loads = 0
      page.on("load", () => {
        loads += 1
      })
      await world.server.restart({
        whileStopped: () => claude.queueTurn(screeningTurn([{ do: "hang" }])),
      })
      const backAtMs = world.clock.wallNow()
      const restarted = await people.owner.app()
      const resumed = await askOf(restarted, conversationId)
      assert.ok(
        world.clock.wallNow() < deadline,
        "the gateway came back too late to see the ask still screened",
      )
      assert.equal(resumed?.askId, askId)
      assert.equal(
        resumed?.shownAtMs,
        undefined,
        "a restart does not show the ask before its deadline",
      )
      assert.equal(
        resumed?.screeningDeadlineMs,
        deadline,
        "a restart keeps the deadline the ask was given",
      )
      assert.equal(
        await view.locator(`[data-decisions-decide="${askId}"]`).count(),
        0,
        "Decisions still holds the ask back after the restart",
      )

      const shown = await waitForShownAsk(restarted, conversationId, abort)
      assert.equal(shown.askId, askId)
      const shownAtMs = shown.shownAtMs ?? 0
      const dueAtMs = Math.max(deadline, backAtMs)
      assert.ok(
        shownAtMs >= deadline,
        `shown ${deadline - shownAtMs} ms before its deadline`,
      )
      assert.ok(
        shownAtMs <= dueAtMs + LATEST_AFTER_DUE_MS,
        `shown ${shownAtMs - dueAtMs} ms after it was due`,
      )

      const decide = view.locator(`[data-decisions-decide="${askId}"]`)
      await decide.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(
        await decide.locator("[data-decisions-question]").innerText(),
        ASK.question,
      )
      await waitFor(
        () => entry.getAttribute("aria-label"),
        (label) => label === "Decisions 1 waiting on you",
        abort,
        "the Decisions count to include the ask",
      )
      await view
        .locator("[data-decisions-screening]")
        .waitFor({ state: "detached", timeout: STEP_MS })
      assert.equal(loads, 0, "the ask arrived in the open window without a reload")
      assert.equal(
        await outcomeOf(restarted, conversationId, askId),
        undefined,
        "the deadline shows the ask and decides nothing",
      )

      await closeDecisions(view)
      await waitingRow.first().waitFor({ state: "visible", timeout: STEP_MS })
      await page
        .locator(`[data-owner-ask="${askId}"] [data-owner-ask-decide]`)
        .waitFor({ state: "visible", timeout: STEP_MS })
    } finally {
      await window.close()
    }
  },
)
