import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import { messageText } from "../../desktop/pages/composer.ts"
import { ACCESS_VALUES, chat, openChat, pickAccessMode } from "../pages/chat.ts"
import { seedConversation } from "../turns.ts"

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
    const before = await client.sessions.get({ sessionId: conversationId })
    assert.equal(before.approvalMode, "ask")

    const publishedModes: string[] = []
    const publishedRevisions: string[] = []
    const stop = new AbortController()
    const following = (async () => {
      const { signal } = stop
      for await (const { changes } of client.sessions.followView(conversationId, {
        signal,
      })) {
        publishedModes.push(...changes.map(({ view }) => view.approvalMode))
        publishedRevisions.push(...changes.map(({ view }) => view.revision))
      }
    })()
    following.catch(() => undefined)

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
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).approvalMode,
        (mode) => mode === "auto",
        abort,
        "confirmed Auto mode to publish without transcript output",
      )
      const afterAuto = await client.sessions.get({ sessionId: conversationId })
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

      await client.sessions.setApprovalMode({ sessionId: conversationId, mode: "auto" })
      const repeated = await client.sessions.get({ sessionId: conversationId })
      assert.equal(repeated.revision, afterAuto.revision)

      await pickAccessMode(window.page, dock, "ask", abort)
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).approvalMode,
        (mode) => mode === "ask",
        abort,
        "confirmed Ask mode to publish without transcript output",
      )
      const returned = await client.sessions.get({ sessionId: conversationId })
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
      assert.equal(await messageText(field), "Keep this draft across mode changes")
      assert.deepEqual(window.errors(), [])
    } finally {
      stop.abort()
      await window.close()
      await following
    }
  },
)
