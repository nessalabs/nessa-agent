import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../../turns/pages/chat.ts"
import { STEP_MS, seedConversation, waitForTurn } from "../../turns/turns.ts"

const ASK = {
  question: "Retry failed webhooks in place, or through a queue?",
  summary: "Three webhook failures this week lost orders.",
  background: "Stripe retried each one, but our handler had already timed out.",
  choices: [
    {
      label: "Add a retry queue",
      consequence: "Failures wait in a queue and replay in order.",
      detail: [
        "A queue keeps each failed event until the handler takes it.",
        "",
        "```mermaid",
        "sequenceDiagram",
        "  Stripe->>Handler: event",
        "  Handler->>Queue: park on failure",
        "  Queue->>Handler: replay",
        "```",
      ].join("\n"),
      effort: "medium",
      undo: "easy",
    },
    {
      label: "Retry in place",
      consequence: "The handler tries three times before giving up.",
      effort: "small",
      undo: "easy",
    },
  ],
  recommended: 0,
  reason: "Nothing is lost when the handler is down for longer than a retry.",
}

export default story(
  {
    rule: "DPILL-006",
    scenario: "chat-pill-opens-modal",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "chat that asks how to retry webhooks",
      abort,
    )

    const window = await people.owner.window("chromium", { host: "desktop" })
    const answers: string[] = []
    window.page.on("websocket", (socket) => {
      socket.on("framesent", (frame) => {
        const text =
          typeof frame.payload === "string" ? frame.payload : frame.payload.toString()
        if (text.includes("expectedAskId")) answers.push(text)
      })
    })
    try {
      await openChat(window.page, conversationId)
      await window.page
        .locator(`${chat.row(conversationId)}[aria-selected="true"]`)
        .waitFor({ state: "visible", timeout: STEP_MS })

      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask owner for a decision",
            call: { server: "nessa-agents", tool: "ask_owner", arguments: ASK },
            save: "asked",
          },
          { do: "text", chunks: ["Waiting on your decision."] },
          { do: "end" },
        ],
      })
      const before = new Set(
        (await client.conversation.read(conversationId)).messages.map(
          (each) => each.executionId,
        ),
      )
      const prompt = "ask how to retry webhooks"
      await client.conversation.submit(
        client.conversation.prepare(conversationId, prompt),
      )
      const { view: asked } = await waitForTurn(
        client,
        conversationId,
        before,
        prompt,
        abort,
        "ask_owner turn to complete",
      )
      const rowAsk = async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => each.conversationId === conversationId,
        )?.ask
      const ask = await waitFor(
        rowAsk,
        (found) => found !== undefined,
        abort,
        "conversation row to carry the ask",
      )
      assert.ok(ask)
      assert.equal(ask.choices[0]?.detail, ASK.choices[0].detail)

      const pill = window.page.locator(
        `[data-owner-ask="${ask.askId}"] .decision-chat-pill`,
      )
      await pill
        .locator("[data-owner-ask-decide]")
        .waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(
        (await pill.innerText()).replace(/\s+/g, " ").trim(),
        `${ASK.question} Decide`,
      )

      await pill.locator("[data-owner-ask-decide]").click({ timeout: STEP_MS })
      const view = window.page.locator(`${chat.decisionsView}[data-place="modal"]`)
      const page = view.locator(`[data-decisions-decide="${ask.askId}"]`)
      await page.waitFor({ state: "visible", timeout: STEP_MS })
      assert.match(
        await page.locator("[data-decisions-reason]").innerText(),
        /Add a retry queue/,
      )
      assert.equal(await page.locator("[data-decisions-option]").count(), 2)
      await page
        .locator('[data-decisions-option="Add a retry queue"] svg')
        .first()
        .waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(await page.locator("[data-decisions-compare]").count(), 1)

      await page
        .locator('[data-decisions-choice="Retry in place"]')
        .click({ timeout: STEP_MS })
      await page.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      await page
        .locator("[data-decisions-held]")
        .waitFor({ state: "visible", timeout: STEP_MS })
      await page.locator("[data-decisions-undo]").click({ timeout: STEP_MS })
      await page
        .locator("[data-decisions-held]")
        .waitFor({ state: "detached", timeout: STEP_MS })

      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Adding the retry queue."] }, { do: "end" }],
      })
      await window.page.keyboard.press("a")
      await page.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      const seen = new Set(asked.messages.map((each) => each.executionId))
      const { turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        "Add a retry queue",
        abort,
        "the recommended answer to reach the agent",
      )
      assert.equal(turn.status, "completed")
      await waitFor(
        rowAsk,
        (current) => current === undefined,
        abort,
        "the ask to clear after the answer",
      )
      assert.equal(answers.length, 1, "Undo sent nothing; only the second answer left")
      assert.ok(answers[0]?.includes("Add a retry queue"))
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
