import assert from "node:assert/strict"
import type { CheckContext } from "../src/api.ts"
import { preparedMessage } from "../src/client-steps.ts"
import { waitFor } from "../src/index.ts"
import { STEP_MS, replyText, waitForTurn } from "../turns/turns.ts"
import { allowInPanel, asksToRun, inThePanel } from "./panel-questions.ts"

const PLUS = ".nessa-panel [data-composer-tray-trigger]"
const TRAY = '.nessa-panel .nessa-composer-tray[role="dialog"]'

export async function picksAccessDuringATurn(
  context: CheckContext,
  browser: "chromium" | "webkit",
): Promise<void> {
  const { abort } = context
  await inThePanel(context, browser, "Panel approval chat", async (chat) => {
    const { client, agent, conversationId, panel, type } = chat
    const read = () => client.sessions.get({ sessionId: conversationId })
    const seen = async () =>
      new Set((await read()).messages.map((message) => message.turnId))
    const questions = panel.locator(".question-dock")
    const tray = panel.locator(TRAY)
    const row = tray.getByRole("button", { name: /^Tool approval/ })
    const openTray = async () => {
      await panel.locator(PLUS).click({ timeout: STEP_MS })
      await row.waitFor({ timeout: STEP_MS })
    }
    const pick = async (name: "Auto" | "Full") => {
      await openTray()
      assert.equal(await row.isEnabled(), true, "the row works during a turn")
      await row.click({ timeout: STEP_MS })
      await tray.getByRole("radio", { name, exact: true }).click({ timeout: STEP_MS })
      if (name === "Full")
        await tray.getByRole("button", { name: "Turn on" }).click({ timeout: STEP_MS })
    }
    const rowSays = (text: string) =>
      waitFor(
        async () => (await row.innerText()).replace(/\s+/g, " ").trim(),
        (says) => says === text,
        abort,
        `the row to say ${text}`,
      )

    await agent.queueTurn({
      steps: [asksToRun("ls build", "Build listed.", "Build unlisted."), { do: "end" }],
    })
    const beforeKept = await seen()
    await type("list the build")
    await questions.waitFor({ timeout: STEP_MS })
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["Second done."] }, { do: "end" }],
    })
    const waiting = "then say so"
    await client.chat.send(await preparedMessage(conversationId, waiting))
    await waitFor(
      read,
      (view) => view.pending.length === 1,
      abort,
      "the second message to wait",
    )
    await pick("Auto")
    await rowSays("Tool approval Auto")
    assert.equal((await read()).approvalMode, "ask", "the gateway has not taken it yet")
    assert.equal(await panel.locator('.nessa-panel [role="alert"]').count(), 0)
    await panel.keyboard.press("Escape")
    await allowInPanel(panel, "Run this command?")
    await waitForTurn(
      client,
      conversationId,
      beforeKept,
      waiting,
      abort,
      "the waiting message to be answered",
    )
    await waitFor(
      read,
      (view) => view.approvalMode === "auto",
      abort,
      "the kept pick to be taken once the chat is at rest",
    )

    await agent.queueTurn({
      steps: [
        asksToRun("rm -rf build", "Build cleared.", "Build kept."),
        asksToRun("npm test", "Tests ran.", "Tests skipped."),
        { do: "end" },
      ],
    })
    const asked = "clear it and test"
    const beforeRaise = await seen()
    await type(asked)
    await questions.waitFor({ timeout: STEP_MS })
    await pick("Full")
    const { turn } = await waitForTurn(
      client,
      conversationId,
      beforeRaise,
      asked,
      abort,
      "the raised turn to end without an answer",
    )
    assert.equal(turn.status, "completed")
    const reply = replyText(turn)
    assert.ok(reply.includes("Build cleared."), "the question that waited was allowed")
    assert.ok(reply.includes("Tests ran."), "the next one was not asked")
    await questions.waitFor({ state: "detached", timeout: STEP_MS })
    assert.equal((await read()).approvalMode, "full")
    await rowSays("Tool approval Full")
  })
}
