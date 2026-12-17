import assert from "node:assert/strict"
import { rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type { ConversationView, ConversationViewCursor } from "@nessa/client"
import { listedModels, otherModel } from "../pages/listed-models.ts"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import { assertComposerSaysNothing, chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  agentControlDir,
  isEnded,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "AGENTSEL-003",
    scenario: "failed-model-control-settles",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const controlDir = agentControlDir(world.gateway.namespace, "codex")
    const modelFault = join(controlDir, "model")
    const resumeFault = join(controlDir, "session-resume")

    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed failed model control chat",
      abort,
    )
    const before = await client.conversation.read(conversationId)
    const listed = await listedModels(client)
    const current = listed.find(
      (row) => row.agent === "codex" && row.modelId === before.runtime?.model,
    )
    const target = otherModel(listed, current)
    assert.ok(current && target, "the gateway must list a second model for codex")

    const window = await people.owner.window("chromium")
    try {
      await advancedMode(window.page, abort)
      await closeSettings(window.page, abort)
      const dock = await openChat(window.page, conversationId)

      let latest: ConversationView | null = null
      let cursor: ConversationViewCursor | undefined
      let following: { close(): Promise<void> } | null = null
      const follow = async () => {
        following = await client.subscriptions.view(
          conversationId,
          {
            view: (frame) => {
              latest = frame.view
              cursor = frame.cursor
            },
            ended: () => {
              following = null
            },
          },
          cursor === undefined ? {} : { after: cursor },
        )
      }
      await follow()

      try {
        await codex.queueTurn({
          steps: [{ do: "pause", ms: 30_000 }, { do: "end" }],
        })
        await sendFromDock(
          client,
          conversationId,
          dock,
          "pause before failed model change",
        )
        await dock
          .getByRole("button", { name: "Stop", exact: true })
          .waitFor({ state: "visible", timeout: STEP_MS })

        writeFileSync(modelFault, "")
        let answer: string
        try {
          answer = await client.conversation
            .setModel(conversationId, target.modelId)
            .then(
              () => "applied",
              (error: { readonly code?: string; readonly message?: string }) =>
                error.code ?? error.message ?? "error",
            )
        } finally {
          rmSync(modelFault, { force: true })
        }
        assert.notEqual(answer, "applied")

        const quiet = await waitFor(
          async () => {
            if (following === null) await follow().catch(() => {})
            const currentView = latest
            if (currentView === null) return undefined
            const unsettled =
              currentView.modelChange !== undefined ||
              currentView.messages.some((each) => !isEnded(each.status))
            return unsettled ? undefined : currentView
          },
          (view) => view !== undefined,
          abort,
          "conversation to settle after failed model control",
        )
        assert.ok(quiet)
        await assertComposerSaysNothing(dock, "after failed model control")
      } finally {
        const sub = following as { close(): Promise<void> } | null
        await sub?.close().catch(() => {})
      }

      await codex.queueTurn({
        steps: [
          { do: "text", chunks: ["Answered after failed control."] },
          { do: "end" },
        ],
      })
      const afterFailedPrompt = "message after failed model control"
      const seenAfterFailed = await sendFromDock(
        client,
        conversationId,
        dock,
        afterFailedPrompt,
      )
      const { turn: afterFailedTurn } = await waitForTurn(
        client,
        conversationId,
        seenAfterFailed,
        afterFailedPrompt,
        abort,
        "message after failed model control to complete",
      )
      assert.equal(afterFailedTurn.status, "completed")

      await codex.queueTurn({
        steps: [{ do: "pause", ms: 30_000 }, { do: "end" }],
      })
      await sendFromDock(client, conversationId, dock, "pause before stuck model control")
      await dock
        .getByRole("button", { name: "Stop", exact: true })
        .waitFor({ state: "visible", timeout: STEP_MS })

      writeFileSync(modelFault, "")
      writeFileSync(resumeFault, "")
      try {
        const answer = await client.conversation
          .setModel(conversationId, target.modelId)
          .then(
            () => "applied",
            (error: { readonly code?: string; readonly message?: string }) =>
              error.code ?? error.message ?? "error",
          )
        rmSync(modelFault, { force: true })
        assert.notEqual(answer, "applied")

        const settled = await waitFor(
          async () => {
            const view = await client.conversation.read(conversationId).catch(() => null)
            return view !== null &&
              view.modelChange === undefined &&
              view.messages.every((each) => isEnded(each.status)) &&
              view.messages.at(-1)?.status === "completed"
              ? view
              : undefined
          },
          (view) => view !== undefined,
          abort,
          "refused model change to settle and its turn to be answered again on its own",
        )
        assert.equal(
          settled?.runtime?.model,
          current.modelId,
          "the chat stays on the model it ran before the refused change",
        )

        const field = dock.getByRole("textbox", { name: "Message" })
        await field.fill("draft after model change settled")
        await waitFor(
          async () =>
            (await dock.getByRole("button", { name: "Send", exact: true }).count()) > 0
              ? await dock
                  .getByRole("button", { name: "Send", exact: true })
                  .isEnabled({ timeout: 1_000 })
                  .catch(() => false)
              : false,
          (enabled) => enabled,
          abort,
          "Send to be enabled once the model change settled",
        )
        await assertComposerSaysNothing(dock, "after the model change settled")
        const attention = await dock
          .locator(chat.pickerNote)
          .getAttribute("data-attention", { timeout: 1_000 })
          .catch(() => null)
        assert.notEqual(attention, "warning", "nothing is left pending on the picker")
        await field.fill("")
      } finally {
        rmSync(modelFault, { force: true })
        rmSync(resumeFault, { force: true })
      }

      const shown = await dock
        .locator(chat.modelChip)
        .getAttribute("aria-label")
        .catch(() => null)
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Settled after recovery."] }, { do: "end" }],
      })
      const settlePrompt = "send after stuck model control"
      const seenSettle = await sendFromDock(client, conversationId, dock, settlePrompt)
      const { view: settledView, turn: settledTurn } = await waitForTurn(
        client,
        conversationId,
        seenSettle,
        settlePrompt,
        abort,
        "send after stuck model control to settle and complete",
      )
      assert.equal(settledTurn.status, "completed")
      const ran = listed.find(
        (row) => row.agent === "codex" && row.modelId === settledView.runtime?.model,
      )
      if (ran !== undefined && shown !== null) {
        assert.ok(
          shown.includes(ran.displayName),
          `picker showed ${JSON.stringify(shown)} while turn ran on ${ran.displayName}`,
        )
      }
      assert.equal(settledView.modelChange, undefined)
      await assertComposerSaysNothing(dock, "after send settled model change")
      assert.deepEqual(window.errors(), [])
    } finally {
      rmSync(modelFault, { force: true })
      rmSync(resumeFault, { force: true })
      await window.close()
    }
  },
)
