import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  chat,
  hostNotices,
  openChat,
  openHostNotice,
  waitForNoticeTakenBack,
} from "../pages/chat.ts"
import { STEP_MS, seedConversation, waitForTurn } from "../turns.ts"
import { sendText } from "../../src/client-steps.ts"

const ASK = {
  question: "Keep the old token format?",
  choices: [
    {
      label: "Keep old format",
      consequence: "Existing scripts keep working without edits.",
    },
    {
      label: "Switch to new format",
      consequence: "Smaller tokens; older scripts must be updated.",
    },
  ],
  recommended: 0,
  reason: "Avoids breaking active scripts during rollout.",
}

export default story(
  {
    rule: "REVIEW-006",
    scenario: "ask-owner-decided-in-decisions",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")

    const { conversationId: mainId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "main chat kept open while another asks owner",
      abort,
    )
    const { conversationId: askedId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "named chat that calls ask_owner",
      abort,
    )
    const listed = (await client.calls.sessions.list()).conversations.find(
      (each) => each.conversationId === askedId,
    )
    const title = listed?.title
    assert.ok(title, "seeded conversation must have a title")

    const window = await people.owner.window("chromium", { host: "desktop" })
    try {
      await openChat(window.page, mainId)
      const mainSelected = window.page.locator(
        `${chat.row(mainId)}[aria-selected="true"]`,
      )
      await mainSelected.waitFor({ state: "visible", timeout: STEP_MS })

      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask owner for a decision",
            call: {
              server: "nessa-agents",
              tool: "ask_owner",
              arguments: ASK,
            },
            save: "asked",
          },
          { do: "text", chunks: ["Waiting on your decision."] },
          { do: "end" },
        ],
      })
      const beforeAsk = new Set(
        (await client.calls.sessions.get({ conversationId: askedId })).messages.map(
          (each) => each.executionId,
        ),
      )
      const askPrompt = "ask owner one decision"
      await sendText(client, askedId, askPrompt)
      const { view: afterAsk, turn: askTurn } = await waitForTurn(
        client,
        askedId,
        beforeAsk,
        askPrompt,
        abort,
        "ask_owner turn to complete",
      )
      assert.equal(askTurn.status, "completed")

      const rowAsk = async () => {
        const { conversations } = await client.calls.sessions.list()
        return conversations.find((each) => each.conversationId === askedId)?.ask
      }
      const ask = await waitFor(
        rowAsk,
        (found) => found !== undefined,
        abort,
        "conversation list row to carry ask_owner",
      )
      assert.ok(ask)
      assert.equal(ask.question, ASK.question)
      assert.deepEqual(
        ask.choices.map((each) => each.label),
        ASK.choices.map((each) => each.label),
      )
      assert.equal(ask.recommended, ASK.recommended)
      assert.equal(ask.reason, ASK.reason)

      await window.page
        .locator(`.workspace-list ${chat.needsYou} ${chat.row(askedId)}`)
        .waitFor({ state: "visible", timeout: STEP_MS })

      const notice = await waitFor(
        async () => {
          const notices = await hostNotices(window.page)
          return notices?.up.find(
            (each) =>
              each.conversationId === askedId &&
              each.executionId === ask.askId &&
              each.permissionId === "owner-ask",
          )
        },
        (found) => found !== undefined,
        abort,
        "host notice to post for ask_owner",
      )
      assert.ok(notice)
      assert.equal(notice.title, ASK.question)
      assert.equal(notice.body, title)
      assert.equal(await mainSelected.count(), 1)

      const listeners = await openHostNotice(window.page, askedId)
      assert.equal(listeners, 1)

      const card = window.page.locator(`[data-owner-ask="${ask.askId}"]`)
      await card.waitFor({ state: "visible", timeout: STEP_MS })
      const suggestion = ASK.choices[ASK.recommended].label
      assert.ok((await card.getByText(ASK.question).count()) > 0)

      await card.locator("[data-owner-ask-decide]").click({ timeout: STEP_MS })
      const view = window.page.locator(chat.decisionsView)
      const decide = view.locator(`[data-decisions-decide="${ask.askId}"]`)
      await decide.waitFor({ state: "visible", timeout: STEP_MS })

      assert.equal(await decide.locator("[data-decisions-suggested]").count(), 1)
      assert.ok(
        (await decide
          .locator(`[data-decisions-option="${suggestion}"] [data-decisions-suggested]`)
          .count()) > 0,
      )
      for (const choice of ASK.choices) {
        assert.ok((await decide.getByText(choice.consequence).count()) > 0)
      }

      const other = ASK.choices[1].label
      await decide
        .locator(`[data-decisions-choice="${other}"]`)
        .click({ timeout: STEP_MS })
      assert.equal((await rowAsk())?.askId, ask.askId)

      await codex.queueTurn({
        steps: [{ do: "text", chunks: [`Answered: ${other}`] }, { do: "end" }],
      })
      const seenBeforeAnswer = new Set(afterAsk.messages.map((each) => each.executionId))
      await decide.locator("[data-decisions-send]").click({ timeout: STEP_MS })

      const { turn: answerTurn } = await waitForTurn(
        client,
        askedId,
        seenBeforeAnswer,
        other,
        abort,
        "decision choice turn to complete",
      )
      assert.equal(answerTurn.status, "completed")
      await window.page
        .getByText(`Answered: ${other}`)
        .first()
        .waitFor({ timeout: STEP_MS })
      await card.waitFor({ state: "detached", timeout: STEP_MS })
      await decide.waitFor({ state: "detached", timeout: STEP_MS })

      const why = view.locator("[data-decisions-why]")
      await why.waitFor({ state: "visible", timeout: STEP_MS })
      await why.press("Escape")
      await why.waitFor({ state: "detached", timeout: STEP_MS })
      await window.page.keyboard.press("Escape")
      await view.waitFor({ state: "detached", timeout: STEP_MS })

      await waitFor(
        rowAsk,
        (current) => current === undefined,
        abort,
        "list row ask to clear after answering",
      )
      await waitForNoticeTakenBack(
        window.page,
        notice,
        abort,
        "ask_owner host notice to withdraw after answering",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
