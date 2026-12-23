import assert from "node:assert/strict"
import type { ConversationView } from "@nessa/client/internal"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import { ACCESS_VALUES, chat, openChat, pickAccessMode } from "../pages/chat.ts"
import { STEP_MS, seedConversation } from "../turns.ts"

export default story(
  {
    rule: "ACCESS-001",
    scenario: "mode-published-without-output",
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
      "seed mode-without-output conversation",
      abort,
      "ask",
    )
    const before = await client.calls.sessions.get({ conversationId })
    assert.equal(before.approvalMode, "ask")

    const publishedModes: string[] = []
    const publishedRevisions: string[] = []
    const sub = await client.subscriptions.view(conversationId, {
      view: (frame: { readonly view: ConversationView }) => {
        publishedModes.push(frame.view.approvalMode)
        publishedRevisions.push(frame.view.revision)
      },
      ended: () => {},
    })

    const window = await people.owner.window("chromium")
    try {
      await advancedMode(window.page, abort)
      await closeSettings(window.page, abort)
      const dock = await openChat(window.page, conversationId)
      const shield = dock.locator(chat.accessShield)
      const field = dock.getByRole("textbox", { name: "Message" })
      await field.fill("Keep this draft across mode changes")

      await pickAccessMode(window.page, dock, "auto", abort)
      await waitFor(
        async () => (await client.calls.sessions.get({ conversationId })).approvalMode,
        (mode) => mode === "auto",
        abort,
        "confirmed Auto mode to publish without transcript output",
      )
      const afterAuto = await client.calls.sessions.get({ conversationId })
      assert.equal(afterAuto.approvalMode, "auto")
      assert.notEqual(afterAuto.revision, before.revision)
      assert.equal(afterAuto.messages.length, before.messages.length)
      await waitFor(
        async () =>
          (await shield.count()) > 0
            ? await shield
                .getAttribute("data-access-mode", { timeout: 1_000 })
                .catch(() => null)
            : null,
        (mode) => mode === ACCESS_VALUES.auto,
        abort,
        "access shield to reflect auto-approval",
      )
      await waitFor(
        () => publishedModes.includes("auto"),
        (seen) => seen,
        abort,
        "view subscription to receive confirmed Auto mode",
      )

      await client.calls.sessions.setApprovalMode({ conversationId, mode: "auto" })
      const repeated = await client.calls.sessions.get({ conversationId })
      assert.equal(repeated.revision, afterAuto.revision)

      await pickAccessMode(window.page, dock, "ask", abort)
      await waitFor(
        async () => (await client.calls.sessions.get({ conversationId })).approvalMode,
        (mode) => mode === "ask",
        abort,
        "confirmed Ask mode to publish without transcript output",
      )
      const returned = await client.calls.sessions.get({ conversationId })
      assert.equal(returned.approvalMode, "ask")
      assert.notEqual(returned.revision, afterAuto.revision)
      assert.equal(returned.messages.length, before.messages.length)
      await waitFor(
        async () =>
          (await shield.count()) > 0
            ? await shield
                .getAttribute("data-access-mode", { timeout: 1_000 })
                .catch(() => null)
            : null,
        (mode) => mode === ACCESS_VALUES.ask,
        abort,
        "access shield to reflect ask-approval",
      )
      await waitFor(
        () => publishedRevisions.includes(returned.revision),
        (seen) => seen,
        abort,
        "view subscription to receive returned Ask revision",
      )
      assert.equal(
        await field.inputValue({ timeout: STEP_MS }),
        "Keep this draft across mode changes",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await sub.close().catch(() => {})
      await window.close()
    }
  },
)
