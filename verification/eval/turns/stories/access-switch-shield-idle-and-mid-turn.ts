import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import {
  ACCESS_VALUES,
  answerReviewCard,
  chat,
  openChat,
  pickAccessMode,
} from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "ACCESS-001",
    scenario: "pick-auto-then-full",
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
      "seed access mode switch conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    try {
      await advancedMode(window.page, abort)
      await closeSettings(window.page, abort)
      const dock = await openChat(window.page, conversationId)
      const shield = dock.locator(chat.accessShield)

      await pickAccessMode(window.page, dock, "auto", abort)
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).approvalMode,
        (mode) => mode === "auto",
        abort,
        "gateway to confirm auto approval mode",
      )
      await waitFor(
        async () =>
          (await shield.count()) > 0
            ? await shield
                .getAttribute("data-access-mode", { timeout: 1_000 })
                .catch(() => null)
            : null,
        (mode) => mode === ACCESS_VALUES.auto,
        abort,
        "access shield to reflect auto mode",
      )

      await pickAccessMode(window.page, dock, "full", abort)
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).approvalMode,
        (mode) => mode === "full",
        abort,
        "gateway to confirm full approval mode",
      )
      await waitFor(
        async () =>
          (await shield.count()) > 0
            ? await shield
                .getAttribute("data-access-mode", { timeout: 1_000 })
                .catch(() => null)
            : null,
        (mode) => mode === ACCESS_VALUES.full,
        abort,
        "access shield to reflect full mode",
      )

      await codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: "Report the rows",
            kind: "execute",
            rawInput: { command: "echo rows" },
            allow: [{ do: "text", chunks: ["Ran under full access."] }, { do: "end" }],
            deny: [{ do: "text", chunks: ["Should not deny."] }, { do: "end" }],
          },
        ],
      })
      const fullPrompt = "run tool under full access"
      const seenFull = await sendFromDock(client, conversationId, dock, fullPrompt)
      const { view: fullView, turn: fullTurn } = await waitForTurn(
        client,
        conversationId,
        seenFull,
        fullPrompt,
        abort,
        "full access turn to complete without review",
      )
      assert.equal(fullTurn.status, "completed")
      assert.equal(fullView.permissions.length, 0)
      assert.ok(replyText(fullTurn).includes("Ran under full access."))

      await pickAccessMode(window.page, dock, "ask", abort)
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).approvalMode,
        (mode) => mode === "ask",
        abort,
        "gateway to confirm return to ask mode",
      )
      await waitFor(
        async () =>
          (await shield.count()) > 0
            ? await shield
                .getAttribute("data-access-mode", { timeout: 1_000 })
                .catch(() => null)
            : null,
        (mode) => mode === ACCESS_VALUES.ask,
        abort,
        "access shield to reflect ask mode",
      )

      await codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: "Report the rows",
            kind: "execute",
            rawInput: { command: "echo ask-allow" },
            allow: [{ do: "text", chunks: ["Allowed in ask mode."] }, { do: "end" }],
            deny: [{ do: "text", chunks: ["Denied in ask mode."] }, { do: "end" }],
          },
        ],
      })
      const askPrompt = "run tool under ask mode"
      const seenAsk = await sendFromDock(client, conversationId, dock, askPrompt)
      await answerReviewCard(
        client,
        window.page,
        conversationId,
        "allow",
        abort,
        "Report the rows",
      )
      const { turn: askTurn } = await waitForTurn(
        client,
        conversationId,
        seenAsk,
        askPrompt,
        abort,
        "ask mode turn to complete after Allow",
      )
      assert.equal(askTurn.status, "completed")
      assert.ok(replyText(askTurn).includes("Allowed in ask mode."))

      await codex.queueTurn({
        steps: [
          { do: "text", chunks: ["Working before mid-turn switch."] },
          { do: "pause", ms: 2_500 },
          { do: "text", chunks: [" Finished mid-turn switch."] },
          { do: "end" },
        ],
      })
      const midPrompt = "switch access mid-turn"
      const seenMid = await sendFromDock(client, conversationId, dock, midPrompt)
      const stopButton = dock.getByRole("button", { name: "Stop", exact: true })
      await waitFor(
        async () =>
          (await stopButton.count()) > 0
            ? await stopButton.isVisible().catch(() => false)
            : false,
        (visible) => visible,
        abort,
        "Stop button to appear during running turn",
      )

      await pickAccessMode(window.page, dock, "full", abort)
      await waitFor(
        async () =>
          (await shield.count()) > 0
            ? await shield
                .getAttribute("data-access-mode", { timeout: 1_000 })
                .catch(() => null)
            : null,
        (mode) => mode === ACCESS_VALUES.full,
        abort,
        "access shield to update immediately mid-turn",
      )
      const { turn: midTurn } = await waitForTurn(
        client,
        conversationId,
        seenMid,
        midPrompt,
        abort,
        "mid-turn switch conversation to settle",
      )
      assert.equal(midTurn.status, "completed")
      assert.equal(
        (await client.sessions.get({ sessionId: conversationId })).approvalMode,
        "full",
      )
      assert.equal(
        await shield.getAttribute("data-access-mode", { timeout: STEP_MS }),
        ACCESS_VALUES.full,
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
