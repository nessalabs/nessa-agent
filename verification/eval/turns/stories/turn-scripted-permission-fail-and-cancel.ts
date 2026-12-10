import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { answerReviewCard, chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  exhaustFailedTurnRetries,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "TURN-003",
    scenario: "scripted-permission-fail-and-cancel",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId: firstId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed permission and failure chat",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, firstId)
      const pane = window.page.locator(chat.focusedPane)

      const reviewTitle = "Inspect workspace status"
      await codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: reviewTitle,
            kind: "execute",
            rawInput: { command: "echo status-ok" },
            allow: [{ do: "text", chunks: ["Permission allowed reply."] }, { do: "end" }],
            deny: [{ do: "text", chunks: ["Permission denied reply."] }, { do: "end" }],
          },
        ],
      })
      const permPrompt = "run reviewed workspace status"
      const seenPerm = await sendFromDock(client, firstId, dock, permPrompt)
      await answerReviewCard(client, window.page, firstId, "allow", abort, reviewTitle)
      const { turn: permTurn } = await waitForTurn(
        client,
        firstId,
        seenPerm,
        permPrompt,
        abort,
        "allowed permission turn to complete",
      )
      assert.equal(permTurn.status, "completed")
      assert.ok(replyText(permTurn).includes("Permission allowed reply."))
      await waitFor(
        async () =>
          (await pane.count()) > 0
            ? ((await pane.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text.includes("Permission allowed reply."),
        abort,
        "allowed permission reply to render",
      )

      const failTurnSpec = {
        steps: [
          { do: "text", chunks: ["Spoke before failure. "] },
          { do: "fail", message: "Mid-turn harness error" },
        ],
      }
      await codex.queueTurn(failTurnSpec)
      const failPrompt = "speak then fail mid-turn"
      const seenFail = await sendFromDock(client, firstId, dock, failPrompt)
      const failTries = await exhaustFailedTurnRetries(
        client,
        (turn) => codex.queueTurn(turn),
        firstId,
        seenFail,
        failPrompt,
        failTurnSpec,
        abort,
      )
      const failTurn = failTries[failTries.length - 1]
      assert.ok(failTurn)
      assert.equal(failTurn.status, "failed")
      assert.ok(replyText(failTurn).includes("Spoke before failure."))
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
                paneText:
                  (await pane.textContent({ timeout: 1_000 }).catch(() => "")) ?? "",
              }
            : null,
        (seen) =>
          seen !== null &&
          seen.word.includes("Failed") &&
          seen.title.includes("Mid-turn harness error") &&
          seen.paneText.includes("Spoke before failure."),
        abort,
        "mid-turn failure row to show Failed, diagnostic, and partial text",
      )

      const { conversationId: cancelId } = await seedConversation(
        client,
        (turn) => codex.queueTurn(turn),
        "codex",
        "seed cancel chat",
        abort,
      )
      const cancelDock = await openChat(window.page, cancelId)
      await codex.queueTurn({
        steps: [
          { do: "text", chunks: ["Waiting to be stopped."] },
          { do: "pause", ms: 30_000 },
          { do: "end" },
        ],
      })
      const cancelPrompt = "start pausable turn to stop"
      const seenCancel = await sendFromDock(client, cancelId, cancelDock, cancelPrompt)
      await waitFor(
        async () =>
          (await pane.count()) > 0
            ? ((await pane.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text.includes("Waiting to be stopped."),
        abort,
        "partial text to appear before clicking Stop",
      )
      await cancelDock
        .getByRole("button", { name: "Stop", exact: true })
        .click({ timeout: STEP_MS })
      const { turn: cancelTurn } = await waitForTurn(
        client,
        cancelId,
        seenCancel,
        cancelPrompt,
        abort,
        "stopped turn to settle as cancelled",
      )
      assert.equal(cancelTurn.status, "cancelled")
      assert.ok(replyText(cancelTurn).includes("Waiting to be stopped."))
      const cancelled = pane.locator('[data-turn-terminal="cancelled"]').first()
      await waitFor(
        async () =>
          (await cancelled.count()) > 0
            ? {
                visible: await cancelled.isVisible().catch(() => false),
                paneText:
                  (await pane.textContent({ timeout: 1_000 }).catch(() => "")) ?? "",
              }
            : null,
        (seen) =>
          seen !== null &&
          seen.visible &&
          seen.paneText.includes("Waiting to be stopped."),
        abort,
        "cancelled turn terminal row and partial text to remain visible",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
