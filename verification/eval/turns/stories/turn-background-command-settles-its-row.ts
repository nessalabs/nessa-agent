import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  isEnded,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "TURN-009",
    scenario: "background-command-settles-its-row",
    needs: ["world.local", "agent.mock", "agent.mock.kiro", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed background-task conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await kiro.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Start background task",
            call: {
              server: "nessa-background",
              tool: "start",
              arguments: {
                taskId: "${prompt.id}",
                command: "sleep 8; printf background-eval-output",
                timeoutSeconds: 30,
              },
            },
            save: "background",
          },
          { do: "text", chunks: ["Background task started."] },
          { do: "end" },
        ],
      })

      const prompt = "start background command outliving this turn"
      const seen = await sendFromDock(client, conversationId, dock, prompt)
      const { turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        prompt,
        abort,
        "calling turn that starts background command to complete",
      )
      assert.equal(turn.status, "completed")
      await window.page
        .getByText("Background task started.")
        .first()
        .waitFor({ timeout: STEP_MS })

      const running = await client.calls.sessions.get({ conversationId })
      const task = (running.tools ?? []).find(
        (tool) => tool.executionId === turn.executionId && tool.backgroundTaskId,
      )
      assert.ok(task, "background tool row must exist")
      assert.equal(task.status, "running")

      const row = window.page
        .locator('[data-slot="tool-trace-step"]')
        .filter({ hasText: "Background task" })
        .last()
      await waitFor(
        async () =>
          (await row.count()) > 0 ? await row.getAttribute("data-status") : null,
        (status) => status === "running",
        abort,
        "background tool row to show running",
      )

      const trace = window.page
        .locator('[data-slot="tool-trace"]')
        .filter({ hasText: "Background task" })
        .last()

      const completed = await waitFor(
        async () => {
          const view = await client.calls.sessions.get({ conversationId })
          const original = (view.tools ?? []).find(
            (tool) =>
              tool.toolId === task.toolId && tool.executionId === task.executionId,
          )
          const continuation = view.messages.find(
            (message) =>
              message.executionId === `background-${task.backgroundTaskId}` &&
              isEnded(message.status),
          )
          return original?.status === "completed" && continuation !== undefined
            ? { view, original, continuation }
            : undefined
        },
        (found) => found !== undefined,
        abort,
        "background command to settle its tool row and deliver continuation",
      )
      assert.ok(completed)
      assert.ok((completed.original.details ?? "").includes("background-eval-output"))
      assert.equal(completed.continuation.userText, "")
      assert.equal(
        completed.view.messages.filter(
          (message) => message.executionId === completed.continuation.executionId,
        ).length,
        1,
      )
      await window.page.getByText("Mock reply.").first().waitFor({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await trace.count()) > 0 ? await trace.getAttribute("data-status") : null,
        (status) => status === "complete",
        abort,
        "background tool trace to settle as complete",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
