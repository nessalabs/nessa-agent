import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, seedConversation, waitForTurn } from "../turns.ts"
import { sendText } from "../../src/client-steps.ts"

const QUESTION = {
  message: "Two things before I publish the notes",
  fields: [
    {
      key: "where",
      prompt: "Where should the notes go?",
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
  ],
} as const

export default story(
  {
    rule: "REVIEW-006",
    scenario: "native-question-answered-in-decisions",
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
      "seed native-question conversation",
      abort,
      "ask",
    )

    await claude.queueTurn({
      steps: [
        { do: "question", ...QUESTION, save: "asked" },
        { do: "text", chunks: ["Question answer: ", "${asked}"] },
        { do: "end" },
      ],
    })
    const asking = "ask two-page native question"
    await sendText(client, conversationId, asking)

    const rowQuestions = async () => {
      const { conversations } = await client.calls.sessions.list()
      return conversations.find((each) => each.conversationId === conversationId)
        ?.questions
    }
    await waitFor(
      rowQuestions,
      (questions) => (questions?.length ?? 0) > 0,
      abort,
      "conversation list row to carry the open native question",
    )

    const window = await people.owner.window("chromium")
    await openChat(window.page, conversationId)

    const card = window.page.locator(".decision-pointer[data-question]").first()
    await card.waitFor({ state: "visible", timeout: STEP_MS })
    const said = (await card.innerText()).replace(/\s+/g, " ")
    assert.ok(said.includes(`is asking you ${QUESTION.fields.length} questions`))
    assert.equal(await card.locator("input").count(), 0)
    for (const field of QUESTION.fields) {
      assert.ok(said.includes(field.prompt))
    }

    await card.locator("[data-question-answer]").click({ timeout: STEP_MS })
    const view = window.page.locator(chat.decisionsView)
    const pages = QUESTION.fields.map((field) =>
      view.locator("[data-decisions-decide]", {
        has: window.page.getByText(field.prompt, { exact: true }),
      }),
    )
    await pages[0].waitFor({ state: "visible", timeout: STEP_MS })
    const firstId = await pages[0].getAttribute("data-decisions-decide")
    assert.ok(firstId)

    const picks = QUESTION.fields.map(
      (field, index) => field.options[index % field.options.length],
    )
    for (let index = 0; index < QUESTION.fields.length; index += 1) {
      const shown = pages[index]
      await shown.waitFor({ state: "visible", timeout: STEP_MS })
      const text = (await shown.innerText()).replace(/\s+/g, " ")
      assert.ok(text.includes(`${index + 1} of ${QUESTION.fields.length}`))
      await shown
        .locator(`[data-decisions-choice="${picks[index].label}"]`)
        .click({ timeout: STEP_MS })
      await shown.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      if (index < QUESTION.fields.length - 1) {
        const stillOpen = await rowQuestions()
        assert.ok((stillOpen?.length ?? 0) > 0)
      }
    }

    const { turn } = await waitForTurn(
      client,
      conversationId,
      new Set([firstTurn.executionId]),
      asking,
      abort,
      "native question turn to complete after all pages are decided",
    )
    assert.equal(turn.status, "completed")
    const reply = replyText(turn)
    for (const pick of picks) {
      assert.ok(reply.includes(pick.value), `reply must include ${pick.value}`)
    }

    await waitFor(
      rowQuestions,
      (questions) => (questions?.length ?? 0) === 0,
      abort,
      "list row to drop the answered question",
    )
    const lastPick = picks[picks.length - 1]
    await view
      .locator("[data-decisions-answered]", { hasText: lastPick.label })
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })
    const stillOffered = await view
      .locator("[data-decisions-decide]")
      .evaluateAll(
        (all, id) =>
          all.some((each) => (each as HTMLElement).dataset.decisionsDecide === id),
        firstId,
      )
    assert.equal(stillOffered, false)
    await window.page.keyboard.press("Escape")
    assert.deepEqual(window.errors(), [])
  },
)
