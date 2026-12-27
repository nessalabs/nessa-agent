import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { sendText } from "../../src/client-steps.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation, waitForTurn } from "../turns.ts"

const ASK = {
  question: "Where is the code that trains the model?",
  choices: [
    {
      label: "Choose a folder",
      consequence: "I read the training script there and start from it.",
      undo: "easy",
      picks: "folder",
    },
    {
      label: "Start from nothing",
      consequence: "I write a small training script in this project.",
      undo: "easy",
    },
  ],
  recommended: 0,
  reason: "Your own script already loads the data.",
}

export default story(
  {
    rule: "REVIEW-010",
    scenario: "folder-goes-with-the-answer",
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
      "chat that asks where the code is",
      abort,
    )
    const turnsSoFar = async () =>
      new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
    const rowAsk = async () =>
      (await client.sessions.list()).items.find(
        (each) => each.sessionId === conversationId,
      )?.ask

    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    try {
      await openChat(page, conversationId)
      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask owner where the code is",
            call: { server: "nessa-agents", tool: "ask_owner", arguments: ASK },
            save: "asked",
          },
          { do: "text", chunks: ["Waiting on your folder."] },
          { do: "end" },
        ],
      })
      const beforeAsk = await turnsSoFar()
      const prompt = "ask where the code is"
      await sendText(client, conversationId, prompt)
      await waitForTurn(
        client,
        conversationId,
        beforeAsk,
        prompt,
        abort,
        "ask_owner turn to complete",
      )
      const ask = await waitFor(
        rowAsk,
        (found) => found !== undefined,
        abort,
        "conversation row to carry the ask",
      )
      assert.ok(ask)
      assert.deepEqual(
        ask.choices.map((each) => each.picks),
        ["folder", undefined],
      )

      await page
        .locator(`[data-owner-ask="${ask.askId}"] [data-owner-ask-decide]`)
        .click({ timeout: STEP_MS })
      const decide = page.locator(
        `${chat.decisionsView} [data-decisions-decide="${ask.askId}"]`,
      )
      const choice = decide.locator('[data-decisions-choice="Choose a folder"]')
      const folders = page.locator("[data-folder-window]")

      await choice.click({ timeout: STEP_MS })
      await folders.waitFor({ state: "visible", timeout: STEP_MS })
      await page.keyboard.press("Escape")
      await folders.waitFor({ state: "detached", timeout: STEP_MS })
      await choice.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal((await rowAsk())?.askId, ask.askId)

      await choice.click({ timeout: STEP_MS })
      await folders.getByRole("button", { name: "New folder" }).click()
      await folders
        .getByRole("textbox", { name: "Name of the new folder" })
        .waitFor({ state: "visible", timeout: STEP_MS })
      await page.keyboard.type("Training")
      await page.keyboard.press("Enter")
      await folders
        .getByRole("option", { name: "Training", selected: true })
        .waitFor({ state: "visible", timeout: STEP_MS })
      await folders.getByRole("button", { name: "Choose" }).click()
      await folders.waitFor({ state: "detached", timeout: STEP_MS })

      const words = await decide.locator('[data-decisions-own="note"]').inputValue()
      assert.match(words, /[\\/]Training on \S/)
      assert.equal((await rowAsk())?.askId, ask.askId)

      const beforeAnswer = await turnsSoFar()
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Starting from that folder."] }, { do: "end" }],
      })
      await decide.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      await waitForTurn(
        client,
        conversationId,
        beforeAnswer,
        `Choose a folder. ${words}`,
        abort,
        "the folder to reach the agent",
      )
      await waitFor(
        rowAsk,
        (current) => current === undefined,
        abort,
        "the ask to clear after answering",
      )
      const { items } = await client.sessions.listDecisions({ sessionId: conversationId })
      const outcome = items.find((each) => each.ask.askId === ask.askId)?.outcome
      assert.equal(outcome?.state, "decided")
      assert.equal(outcome?.state === "decided" ? outcome.choice : undefined, 0)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
