import assert from "node:assert/strict"
import { rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import {
  SIGN_IN_REQUIRED_NOTE,
  assertComposerSaysNothing,
  chat,
  openChat,
  pickModel,
} from "../pages/chat.ts"
import { agentControlDir, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

export default story(
  {
    rule: "AGENTSEL-005",
    scenario: "unsigned-switch-refused",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const sessionNewFault = join(
      agentControlDir(world.gateway.namespace, "claude"),
      "session-new",
    )

    const listed = await client.agents.list()
    const claudeEntry = listed.items.find((each) => each.agent === "claude")
    const target = claudeEntry?.models.find(
      (row) => row.modelId === claudeEntry.defaultModel,
    )
    assert.ok(target, "the gateway must list claude's default model")

    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed unsigned switch conversation",
      abort,
    )
    const before = await client.sessions.get({ sessionId: conversationId })
    const own = listed.items
      .find((each) => each.agent === "codex")
      ?.models.find((row) => row.modelId === before.model)
    assert.ok(own, "the gateway must list the conversation's own model")

    const window = await people.owner.window("chromium")
    try {
      await advancedMode(window.page, abort)
      await closeSettings(window.page, abort)
      const dock = await openChat(window.page, conversationId)
      const picker = dock.locator(chat.modelChip)
      const pickerNote = dock.locator(chat.pickerNote)

      writeFileSync(sessionNewFault, "")
      try {
        await pickModel(window.page, dock, target.displayName)
        const refusedPrompt = "message with unsigned switch"
        await sendFromDock(client, conversationId, dock, refusedPrompt)

        await waitFor(
          async () =>
            (await pickerNote.count()) > 0
              ? ((await pickerNote
                  .getAttribute("data-tooltip", { timeout: 1_000 })
                  .catch(() => "")) ?? "")
              : "",
          (tooltip) => tooltip.includes(SIGN_IN_REQUIRED_NOTE),
          abort,
          "picker tooltip to report unsigned agent",
        )
        await assertComposerSaysNothing(dock, "of the refused unsigned switch")

        await waitFor(
          async () =>
            (await picker.count()) > 0
              ? ((await picker
                  .getAttribute("aria-label", { timeout: 1_000 })
                  .catch(() => "")) ?? "")
              : "",
          (label) => label.includes(own.displayName),
          abort,
          "picker to revert to conversation's own model",
        )

        const view = await client.sessions.get({ sessionId: conversationId })
        assert.equal(view.model, before.model)
        assert.equal(view.handoffs.length, 0)
        assert.equal(
          view.messages.some((each) => each.userText === refusedPrompt),
          false,
        )
      } finally {
        rmSync(sessionNewFault, { force: true })
      }

      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Still running on codex."] }, { do: "end" }],
      })
      const afterPrompt = "message after refused unsigned switch"
      const seen = await sendFromDock(client, conversationId, dock, afterPrompt)
      const { view: afterView, turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        afterPrompt,
        abort,
        "next message after refused switch to complete",
      )
      assert.equal(turn.status, "completed")
      assert.equal(afterView.model, before.model)
      assert.deepEqual(window.errors(), [])
    } finally {
      rmSync(sessionNewFault, { force: true })
      await window.close()
    }
  },
)
