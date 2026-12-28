import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import { ACCESS_VALUES, chat, openChat, pickAccessMode } from "../pages/chat.ts"
import { seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

export default story(
  {
    rule: "ACCESS-002",
    scenario: "unavailable-mode-refused",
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
      "seed refused access conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    try {
      let refusedCalls = 0
      await window.page.routeWebSocket(
        /\/(?:browser\/session|connection)(?:\?|$)/,
        (ws) => {
          const server = ws.connectToServer()
          ws.onMessage((raw) => {
            if (typeof raw === "string") {
              try {
                const frame = JSON.parse(raw) as {
                  id?: string
                  method?: string
                  params?: { mode?: string }
                }
                if (
                  frame.method === "sessions.setApprovalMode" &&
                  frame.params?.mode === "full" &&
                  frame.id
                ) {
                  refusedCalls += 1
                  ws.send(
                    JSON.stringify({
                      type: "res",
                      id: frame.id,
                      ok: false,
                      error: {
                        code: "approval_mode_unavailable",
                        message: "Full access is not available for this model",
                      },
                    }),
                  )
                  return
                }
              } catch {
                server.send(raw)
                return
              }
            }
            server.send(raw)
          })
          server.onMessage((raw) => ws.send(raw))
        },
      )

      await window.page.reload({ waitUntil: "domcontentloaded" })
      await waitFor(
        async () => (await window.page.locator("[data-workspace]").count()) > 0,
        (ready) => ready,
        abort,
        "workspace to reconnect through WebSocket interceptor",
      )

      await advancedMode(window.page, abort)
      await closeSettings(window.page, abort)
      const dock = await openChat(window.page, conversationId)
      const shield = dock.locator(chat.accessShield)
      const before = await client.sessions.get({ sessionId: conversationId })
      assert.equal(before.approvalMode, "ask")

      await pickAccessMode(window.page, dock, "full", abort)
      await waitFor(
        () => refusedCalls,
        (count) => count >= 1,
        abort,
        "Full access request to be refused as approval_mode_unavailable",
      )
      await waitFor(
        async () =>
          (await shield.count()) > 0
            ? ((await shield
                .getAttribute("data-tooltip", { timeout: 1_000 })
                .catch(() => "")) ?? "")
            : "",
        (tooltip) => tooltip.includes("This model doesn’t offer that access."),
        abort,
        "access shield tooltip to explain unavailable access choice",
      )

      const afterIdle = await client.sessions.get({ sessionId: conversationId })
      assert.equal(afterIdle.approvalMode, "ask")
      assert.deepEqual(afterIdle.approvalModeChange, before.approvalModeChange)
      assert.deepEqual(
        afterIdle.messages.map((turn) => turn.turnId),
        before.messages.map((turn) => turn.turnId),
      )
      assert.equal(
        await shield.getAttribute("data-access-mode", { timeout: 1_000 }),
        ACCESS_VALUES.ask,
      )

      await codex.queueTurn({
        steps: [
          { do: "text", chunks: ["Running while Full is refused."] },
          { do: "pause", ms: 2_500 },
          { do: "end" },
        ],
      })
      const midPrompt = "refuse Full mid-turn"
      const seenMid = await sendFromDock(client, conversationId, dock, midPrompt)
      const stopButton = dock.getByRole("button", { name: "Stop", exact: true })
      await waitFor(
        async () =>
          (await stopButton.count()) > 0
            ? await stopButton.isVisible().catch(() => false)
            : false,
        (visible) => visible,
        abort,
        "Stop button to appear before mid-turn refused access choice",
      )

      const callsBeforeMid = refusedCalls
      await pickAccessMode(window.page, dock, "full", abort)
      await waitFor(
        () => refusedCalls,
        (count) => count > callsBeforeMid,
        abort,
        "mid-turn Full access request to be refused",
      )
      const { turn: midTurn } = await waitForTurn(
        client,
        conversationId,
        seenMid,
        midPrompt,
        abort,
        "mid-turn conversation to settle after refused Full",
      )
      assert.equal(midTurn.status, "completed")
      assert.equal(
        (await client.sessions.get({ sessionId: conversationId })).approvalMode,
        "ask",
      )
      assert.equal(
        await shield.getAttribute("data-access-mode", { timeout: 1_000 }),
        ACCESS_VALUES.ask,
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
