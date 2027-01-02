import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../../turns/pages/chat.ts"
import { STEP_MS, seedConversation, waitForTurn } from "../../turns/turns.ts"
import { sendText } from "../../src/client-steps.ts"

const choice = (label: string) => ({
  label,
  consequence: `${label}, then carry on.`,
  undo: "easy" as const,
})

const ask = (question: string) => ({
  question,
  choices: [choice("Add a retry queue"), choice("Retry in place")],
  recommended: 0,
  reason: "Nothing is lost when the handler is down for longer than a retry.",
})

export default story(
  {
    rule: "DSET-004",
    scenario: "by-recorded-for-each-writer",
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
      "chat that asks three times how to retry webhooks",
      abort,
    )
    const seen = async () =>
      new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
    const asks = async (question: string) => {
      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask owner for a decision",
            call: { server: "nessa-agents", tool: "ask_owner", arguments: ask(question) },
            save: "asked",
          },
          { do: "text", chunks: ["Waiting on your decision."] },
          { do: "end" },
        ],
      })
      const before = await seen()
      const prompt = `ask: ${question}`
      await sendText(client, conversationId, prompt)
      await waitForTurn(client, conversationId, before, prompt, abort, "the ask turn")
      const found = await waitFor(
        async () =>
          (await client.sessions.list()).items.find(
            (each) => each.sessionId === conversationId,
          )?.ask,
        (current) => current?.question === question,
        abort,
        "the row to carry the ask",
      )
      assert.ok(found)
      return found.askId
    }
    const window = await people.owner.window("chromium", { host: "desktop" })
    const page = window.page
    const answered = async (text: string, act: () => Promise<void>) => {
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["On it."] }, { do: "end" }],
      })
      const before = await seen()
      await act()
      await waitForTurn(client, conversationId, before, text, abort, "the answer turn")
    }
    const pickInPill = (askId: string, label: string) => async () => {
      const pill = page.locator(`[data-owner-ask="${askId}"] .ask-card`)
      await pill.waitFor({ state: "visible", timeout: STEP_MS })
      await pill.locator("[data-owner-ask-decide]").click({ timeout: STEP_MS })
      const decide = page
        .locator(`${chat.decisionsView}[data-place="modal"]`)
        .locator(`[data-decisions-decide="${askId}"]`)
      await decide.waitFor({ state: "visible", timeout: STEP_MS })
      await decide
        .locator(`[data-decisions-choice="${label}"]`)
        .click({ timeout: STEP_MS })
      await decide.locator("[data-decisions-send]").click({ timeout: STEP_MS })
    }
    const typeOnCard = (text: string) => async () => {
      const modal = page.locator(`${chat.decisionsView}[data-place="modal"]`)
      if ((await modal.count()) > 0) {
        await page.keyboard.press("Escape")
        await modal.waitFor({ state: "detached", timeout: STEP_MS })
      }
      const dock = page.locator(chat.dock)
      const field = dock.getByRole("textbox", { name: "Message" })
      await dock
        .locator('.ask-card-option[aria-disabled="false"]')
        .first()
        .waitFor({ state: "visible", timeout: STEP_MS })
      await field.fill(text)
      await dock.getByRole("button", { name: "Send" }).click({ timeout: STEP_MS })
    }
    const outcome = async (askId: string) =>
      waitFor(
        async () =>
          (await client.sessions.listDecisions({ sessionId: conversationId })).items.find(
            (each) => each.ask.askId === askId,
          )?.outcome,
        (found) => found?.state === "decided",
        abort,
        "the ask to be settled",
      )

    try {
      await openChat(page, conversationId)
      await page
        .locator(`${chat.row(conversationId)}[aria-selected="true"]`)
        .waitFor({ state: "visible", timeout: STEP_MS })

      const first = await asks("Retry failed webhooks in place, or through a queue?")
      await answered("Retry in place", pickInPill(first, "Retry in place"))
      const why = page.locator(
        `${chat.decisionsView}[data-place="modal"] [data-decisions-why]`,
      )
      await why.waitFor({ state: "visible", timeout: STEP_MS })
      await why.press("Escape")
      await why.waitFor({ state: "detached", timeout: STEP_MS })
      const byPill = await outcome(first)
      assert.equal(byPill?.settledBy, "pill")
      assert.equal(byPill?.choice, 1)

      const second = await asks("And for failed emails?")
      await answered("Add a retry queue", typeOnCard("Add a retry queue"))
      const byCard = await outcome(second)
      assert.equal(byCard?.settledBy, "pill")
      assert.equal(byCard?.choice, 0)

      const third = await asks("And for failed exports?")
      await answered("Add a retry queue", () =>
        sendText(client, conversationId, "Add a retry queue").then(() => {}),
      )
      const byChat = await outcome(third)
      assert.equal(byChat?.settledBy, "session")
      assert.equal(byChat?.choice, 0)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
