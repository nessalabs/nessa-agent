import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, seedConversation, waitForTurn } from "../turns.ts"
import { sendText } from "../../src/client-steps.ts"

const THREE_PAGE_QUESTION = {
  message: "Three things before publishing the release notes",
  fields: [
    {
      key: "place",
      prompt: "Where should the release notes go?",
      options: [
        { value: "staging", label: "Staging" },
        { value: "production", label: "Production" },
      ],
    },
    {
      key: "when",
      prompt: "When should they go out?",
      options: [
        { value: "today", label: "Today" },
        { value: "tomorrow", label: "Tomorrow" },
      ],
    },
    {
      key: "who",
      prompt: "Who should review them?",
      options: [
        { value: "team", label: "Team" },
        { value: "everyone", label: "Everyone" },
      ],
    },
  ],
} as const

export default story(
  {
    rule: "REVIEW-006",
    scenario: "multi-page-question-in-decisions",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId, firstTurn } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed multi-page question chat",
      abort,
      "ask",
    )

    await claude.queueTurn({
      steps: [
        { do: "question", ...THREE_PAGE_QUESTION, save: "asked" },
        { do: "text", chunks: ["Release decisions: ", "${asked}"] },
        { do: "end" },
      ],
    })
    const prompt = "ask three release-notes questions"
    await sendText(client, conversationId, prompt)

    const rowQuestions = async () => {
      const { conversations } = await client.calls.sessions.list()
      return conversations.find((each) => each.conversationId === conversationId)
        ?.questions
    }
    const waiting = await waitFor(
      rowQuestions,
      (questions) => (questions?.length ?? 0) > 0,
      abort,
      "three-page question to appear on conversation row",
    )
    const questionId = waiting?.[0]?.question
    assert.ok(questionId)

    const window = await people.owner.window("chromium")
    try {
      const waitVisible = async (
        locator: ReturnType<typeof window.page.locator>,
        what: string,
      ) => {
        await waitFor(
          async () =>
            (await locator.count()) > 0
              ? await locator.isVisible().catch(() => false)
              : false,
          (visible) => visible,
          abort,
          what,
        )
      }

      await openChat(window.page, conversationId)
      const card = window.page.locator(".decision-pointer[data-question]").first()
      await waitVisible(card, "question pointer card to become visible")
      const cardText = await card.innerText()
      assert.ok(cardText.includes("is asking you 3 questions"))
      assert.equal(await card.locator("input").count(), 0)

      await card.locator("[data-question-answer]").click({ timeout: STEP_MS })
      const view = window.page.locator(chat.decisionsView)
      await waitVisible(view, "Decisions view to open")

      const page1 = JSON.stringify([questionId, "place"])
      const page2 = JSON.stringify([questionId, "when"])
      const page3 = JSON.stringify([questionId, "who"])
      const on = (id: string) => view.locator(`[data-decisions-decide='${id}']`)

      await waitVisible(on(page1), "first question page to become visible")
      const rows = await view
        .locator("[data-decisions-row]")
        .evaluateAll((nodes) =>
          nodes.map((node) => node.getAttribute("data-decisions-row")),
        )
      for (const id of [page1, page2, page3]) {
        assert.ok(rows.includes(id), `Decisions list must include ${id}`)
      }
      assert.ok((await on(page1).innerText()).includes("1 of 3"))

      await on(page1)
        .locator("[data-decisions-choice='Staging']")
        .click({ timeout: STEP_MS })
      await on(page1).locator("[data-decisions-send]").click({ timeout: STEP_MS })
      await waitVisible(on(page2), "second question page to become visible")
      assert.equal((await rowQuestions())?.length, 1)

      await view.locator(`[data-decisions-row='${page1}']`).click({ timeout: STEP_MS })
      const decided = on(page1).locator("[data-decisions-decided]")
      await waitVisible(decided, "decided state on first page")
      assert.ok((await decided.innerText()).includes("Staging"))

      await on(page1).locator("[data-decisions-change]").click({ timeout: STEP_MS })
      const stagingRadio = on(page1).locator("[data-decisions-choice='Staging']")
      await waitVisible(stagingRadio, "Staging letter to reappear after Change")
      assert.equal(await stagingRadio.getAttribute("aria-checked"), "true")
      await on(page1).locator("[data-decisions-send]").click({ timeout: STEP_MS })
      await waitVisible(on(page2), "second page to reappear after re-deciding first")

      const frame = view.locator(".decisions-view-frame").first()
      await window.page.keyboard.press("ControlOrMeta+\\")
      await waitFor(
        async () =>
          (await frame.count()) > 0
            ? await frame.getAttribute("data-side", { timeout: 1_000 }).catch(() => null)
            : null,
        (side) => side === "closed",
        abort,
        "Decisions side list to close on ControlOrMeta+\\",
      )
      await window.page.keyboard.press("ControlOrMeta+\\")
      await waitFor(
        async () =>
          (await frame.count()) > 0
            ? await frame.getAttribute("data-side", { timeout: 1_000 }).catch(() => null)
            : null,
        (side) => side === "open",
        abort,
        "Decisions side list to reopen on ControlOrMeta+\\",
      )

      await on(page2)
        .locator("[data-decisions-choice='Today']")
        .click({ timeout: STEP_MS })
      await on(page2).locator("[data-decisions-send]").click({ timeout: STEP_MS })
      await waitVisible(on(page3), "third question page to become visible")

      await on(page3)
        .locator("[data-decisions-choice='Team']")
        .click({ timeout: STEP_MS })
      await on(page3).locator("[data-decisions-send]").click({ timeout: STEP_MS })

      const { turn } = await waitForTurn(
        client,
        conversationId,
        new Set([firstTurn.executionId]),
        prompt,
        abort,
        "three-page question turn to complete after last page",
      )
      assert.equal(turn.status, "completed")
      const said = replyText(turn)
      assert.ok(said.includes("staging"))
      assert.ok(said.includes("today"))
      assert.ok(said.includes("team"))

      await waitFor(
        rowQuestions,
        (questions) => (questions?.length ?? 0) === 0,
        abort,
        "row questions to clear after submitting all three pages",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
