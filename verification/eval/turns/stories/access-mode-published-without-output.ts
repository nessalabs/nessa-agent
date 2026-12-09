import assert from "node:assert/strict"
import type { ConversationView } from "@nessa/client"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { ACCESS_VALUES, chat, openChat, pickAccessMode } from "../pages/chat.ts"
import { STEP_MS } from "../turns.ts"

export default story(
  {
    rule: "ACCESS-001",
    scenario: "mode-published-without-output",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const client = await people.owner.app()
    const { conversationId } = await client.conversation.create({
      agent: "codex",
      approvalMode: "ask",
    })
    const before = await client.conversation.read(conversationId)
    assert.equal(before.approvalMode, "ask")
    assert.equal(before.messages.length, 0)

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
      const dock = await openChat(window.page, conversationId)
      const shield = dock.locator(chat.accessShield)
      const field = dock.getByRole("textbox", { name: "Message" })
      await field.fill("Keep this draft across mode changes")

      await pickAccessMode(window.page, dock, "auto", abort)
      await waitFor(
        async () => (await client.conversation.read(conversationId)).approvalMode,
        (mode) => mode === "auto",
        abort,
        "confirmed Auto mode to publish without transcript output",
      )
      const afterAuto = await client.conversation.read(conversationId)
      assert.equal(afterAuto.approvalMode, "auto")
      assert.notEqual(afterAuto.revision, before.revision)
      assert.equal(afterAuto.messages.length, 0)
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

      await client.conversation.setApprovalMode(conversationId, "auto")
      const repeated = await client.conversation.read(conversationId)
      assert.equal(repeated.revision, afterAuto.revision)

      await pickAccessMode(window.page, dock, "ask", abort)
      await waitFor(
        async () => (await client.conversation.read(conversationId)).approvalMode,
        (mode) => mode === "ask",
        abort,
        "confirmed Ask mode to publish without transcript output",
      )
      const returned = await client.conversation.read(conversationId)
      assert.equal(returned.approvalMode, "ask")
      assert.notEqual(returned.revision, afterAuto.revision)
      assert.equal(returned.messages.length, 0)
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
