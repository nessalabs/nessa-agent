import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  exhaustFailedTurnRetries,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "TURN-002",
    scenario: "turn-outcomes-shown-without-not-sent",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed turn outcomes chat",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)
      const pane = window.page.locator(chat.focusedPane)

      const failTurnSpec = {
        steps: [{ do: "fail", message: "Provider connection lost" }],
      }
      await codex.queueTurn(failTurnSpec)
      const failPrompt = "Check the deploy."
      const seenBeforeFail = await sendFromDock(client, conversationId, dock, failPrompt)
      const failTries = await exhaustFailedTurnRetries(
        client,
        (turn) => codex.queueTurn(turn),
        conversationId,
        seenBeforeFail,
        failPrompt,
        failTurnSpec,
        abort,
      )
      const failedTurn = failTries[failTries.length - 1]
      assert.ok(failedTurn)
      assert.equal(failedTurn.status, "failed")

      const failedRow = pane.locator("[data-message-failed]").first()
      await waitFor(
        async () =>
          (await failedRow.count()) > 0
            ? {
                word: (
                  (await failedRow
                    .locator(".workspace-message-failed-word")
                    .textContent({ timeout: 1_000 })
                    .catch(() => "")) ?? ""
                ).trim(),
                title:
                  (await failedRow
                    .getAttribute("title", { timeout: 1_000 })
                    .catch(() => "")) ?? "",
              }
            : null,
        (seen) =>
          seen !== null &&
          seen.word.includes("Failed") &&
          seen.title.includes("Provider connection lost"),
        abort,
        "failed row to show Failed caption and diagnostic title",
      )
      await waitFor(
        async () =>
          (await pane.count()) > 0
            ? ((await pane.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text.includes(failPrompt),
        abort,
        "failed turn user text to remain visible",
      )
      assert.equal(((await pane.textContent()) ?? "").includes("Not sent"), false)

      await codex.queueTurn({
        steps: [
          { do: "text", chunks: ["Halfway"] },
          { do: "pause", ms: 30_000 },
          { do: "end" },
        ],
      })
      const cancelPrompt = "Start a long check."
      const seenBeforeCancel = await sendFromDock(
        client,
        conversationId,
        dock,
        cancelPrompt,
      )
      await waitFor(
        async () =>
          (await pane.count()) > 0
            ? ((await pane.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text.includes("Halfway"),
        abort,
        "partial text Halfway to appear before Stop",
      )
      await dock
        .getByRole("button", { name: "Stop", exact: true })
        .click({ timeout: STEP_MS })

      const { turn: cancelledTurn } = await waitForTurn(
        client,
        conversationId,
        seenBeforeCancel,
        cancelPrompt,
        abort,
        "stopped turn to settle as cancelled",
      )
      assert.equal(cancelledTurn.status, "cancelled")

      const cancelledTerminal = pane.locator('[data-turn-terminal="cancelled"]').first()
      await waitFor(
        async () =>
          (await cancelledTerminal.count()) > 0
            ? await cancelledTerminal.isVisible().catch(() => false)
            : false,
        (visible) => visible,
        abort,
        "cancelled turn terminal row to become visible",
      )
      const paneText = (await pane.textContent()) ?? ""
      assert.ok(paneText.includes("Halfway"))
      assert.ok(paneText.includes("Cancelled"))
      assert.equal(paneText.includes("Not sent"), false)

      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Recovered cleanly."] }, { do: "end" }],
      })
      const nextPrompt = "Confirm chat still answers."
      const seenBeforeNext = await sendFromDock(client, conversationId, dock, nextPrompt)
      const { turn: nextTurn } = await waitForTurn(
        client,
        conversationId,
        seenBeforeNext,
        nextPrompt,
        abort,
        "follow-up turn after failed and cancelled turns to complete",
      )
      assert.equal(nextTurn.status, "completed")
      await waitFor(
        async () =>
          (await pane.count()) > 0
            ? ((await pane.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text.includes("Recovered cleanly."),
        abort,
        "follow-up reply to appear in transcript",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
