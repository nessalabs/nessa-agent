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
  assumptions: [
    { text: "The deploy freeze ended on Monday", basis: "guess" },
    { text: "Stripe retries for three days", basis: "fact" },
  ],
})

export default story(
  {
    rule: "DPILL-009",
    scenario: "rethink-from-assumption",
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
      "chat that asks about webhook retries on a wrong premise",
      abort,
    )
    const seen = async () =>
      new Set(
        (await client.calls.sessions.get({ conversationId })).messages.map(
          (each) => each.executionId,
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
          (await client.calls.sessions.list()).conversations.find(
            (each) => each.conversationId === conversationId,
          )?.ask,
        (current) => current?.question === question,
        abort,
        "the row to carry the ask",
      )
      assert.ok(found)
      assert.deepEqual(found.assumptions, ask(question).assumptions)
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
    const decidePage = async (askId: string) => {
      const modal = page.locator(`${chat.decisionsView}[data-place="modal"]`)
      if ((await modal.count()) > 0) {
        await page.keyboard.press("Escape")
        await modal.waitFor({ state: "detached", timeout: STEP_MS })
      }
      const pill = page.locator(`[data-owner-ask="${askId}"] .decision-chat-pill`)
      await pill.waitFor({ state: "visible", timeout: STEP_MS })
      await pill.locator("[data-owner-ask-decide]").click({ timeout: STEP_MS })
      const decide = page
        .locator(`${chat.decisionsView}[data-place="modal"]`)
        .locator(`[data-decisions-decide="${askId}"]`)
      await decide.waitFor({ state: "visible", timeout: STEP_MS })
      return decide
    }
    const outcome = async (askId: string, state: "decided" | "returned") =>
      waitFor(
        async () =>
          (await client.calls.sessions.listDecisions({ conversationId })).decisions.find(
            (each) => each.ask.askId === askId,
          )?.outcome,
        (found) => found?.state === state,
        abort,
        `the ask to be ${state}`,
      )

    try {
      await openChat(page, conversationId)
      await page
        .locator(`${chat.row(conversationId)}[aria-selected="true"]`)
        .waitFor({ state: "visible", timeout: STEP_MS })

      const wrong = await asks("Retry failed webhooks now that the freeze is over?")
      const words =
        "“The deploy freeze ended on Monday” isn't true. It runs until Friday."
      await answered(`Rethink: ${words}`, async () => {
        const decide = await decidePage(wrong)
        const rows = decide.locator("[data-decisions-assumption]")
        assert.equal(await rows.count(), 2)
        assert.match(await rows.nth(0).innerText(), /A guess/)
        assert.match(await rows.nth(1).innerText(), /Found by the agent/)
        const more = rows.nth(0).locator("[data-decisions-assumption-menu]")
        if (await more.count()) {
          await more.click({ timeout: STEP_MS })
          await page
            .locator('[role="menuitem"][data-decisions-not-true]')
            .click({ timeout: STEP_MS })
        } else
          await rows
            .nth(0)
            .locator("[data-decisions-not-true]")
            .click({ timeout: STEP_MS })
        const field = decide.locator('[data-decisions-own="rethink"]')
        await field.waitFor({ state: "visible", timeout: STEP_MS })
        await field.press("End")
        await field.pressSequentially("It runs until Friday.")
        await field.press("Enter")
        await decide
          .locator("[data-decisions-held]")
          .filter({ hasText: "Sending back" })
          .waitFor({ state: "visible", timeout: STEP_MS })
      })
      const back = await outcome(wrong, "returned")
      assert.equal(
        await page.locator(`${chat.decisionsView} [data-decisions-failure]`).count(),
        0,
        "the window counts the return as sent, not unconfirmed",
      )
      assert.equal(back?.state, "returned")
      assert.equal(back?.settledBy, "pill")
      assert.equal(back?.state === "returned" ? back.reason : undefined, words)

      const noted = await asks("Retry failed webhooks in place, or through a queue?")
      await answered("Retry in place. only for Stripe", async () => {
        const decide = await decidePage(noted)
        await page.keyboard.press("b")
        const field = decide.locator('[data-decisions-own="note"]')
        await field.waitFor({ state: "visible", timeout: STEP_MS })
        await field.fill("only for Stripe")
        await field.press("Enter")
      })
      const decided = await outcome(noted, "decided")
      assert.equal(decided?.state === "decided" ? decided.choice : undefined, 1)
      assert.equal(decided?.settledBy, "pill")
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
