import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "THREAD-010",
    scenario: "plan-pill-shows-steps",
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
      "seed plan-pill conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await kiro.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Update plan (initial)",
            call: {
              server: "nessa-agents",
              tool: "update_plan",
              arguments: {
                steps: [
                  { text: "Read the failing test", status: "done" },
                  { text: "Find where the row is built", status: "in_progress" },
                  { text: "Write the fix", status: "pending" },
                ],
              },
            },
            save: "first",
          },
          {
            do: "tool",
            title: "Update plan (invalid)",
            call: {
              server: "nessa-agents",
              tool: "update_plan",
              arguments: { steps: [{ text: "two\nlines", status: "done" }] },
            },
            save: "bad",
            keepErrors: true,
          },
          {
            do: "tool",
            title: "Update plan (final)",
            call: {
              server: "nessa-agents",
              tool: "update_plan",
              arguments: {
                steps: [
                  { text: "Read the failing test", status: "done" },
                  {
                    text: "Find where the row is built",
                    status: "skipped",
                    note: "The test already names it",
                  },
                  { text: "Write the fix", status: "pending" },
                ],
              },
            },
            save: "last",
          },
          {
            do: "text",
            chunks: [
              "Plan kept: ",
              "${first.steps}",
              " | ",
              "${bad.error}",
              " | ",
              "${last.settled}",
            ],
          },
          { do: "end" },
        ],
      })

      const prompt = "update plan with valid, refused, and final steps"
      const seen = await sendFromDock(client, conversationId, dock, prompt)
      const { view, turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        prompt,
        abort,
        "agent plan turn to complete",
      )
      assert.equal(turn.status, "completed")
      assert.ok(replyText(turn).includes("Plan kept: 3 | plan_step_text | 2"))

      const calls = (view.tools ?? []).filter(
        (tool) =>
          tool.executionId === turn.executionId &&
          tool.mcp?.server === "nessa-agents" &&
          tool.mcp.tool === "update_plan",
      )
      assert.deepEqual(
        calls.map((tool) => tool.status),
        ["completed", "failed", "completed"],
      )
      assert.deepEqual(
        (view.plan?.steps ?? []).map((each) => each.status),
        ["done", "skipped", "pending"],
      )
      assert.ok(view.plan?.version.startsWith(`${turn.executionId}/`))

      const pane = window.page.locator(chat.focusedPane)
      const tray = pane.locator("[data-workspace-tray]")
      const pill = tray.locator(
        '[data-slot="tray-item"][data-value="plan"] [data-slot="tray-pill"]',
      )
      await pill.waitFor({ state: "visible", timeout: STEP_MS })
      await waitFor(
        async () =>
          (await pill.count()) > 0
            ? (await pill.innerText({ timeout: 1_000 }).catch(() => ""))
                .replace(/\s+/g, " ")
                .trim()
            : null,
        (label) => label === "Plan 2/3",
        abort,
        "Plan pill to show 2/3",
      )
      for (const call of calls) {
        assert.equal(
          await pane
            .locator(`[data-slot="tool-trace-step"][data-tool-id="${call.toolId}"]`)
            .count(),
          0,
        )
      }
      assert.equal(
        await tray
          .locator('[data-slot="composer-tray-trailing"] .workspace-jump')
          .count(),
        1,
      )

      await pill.click({ timeout: STEP_MS })
      const panel = tray.getByRole("dialog", { name: "Plan" })
      await panel.waitFor({ state: "visible", timeout: STEP_MS })
      const statusesShown = await panel
        .locator('[data-slot="plan-step"]')
        .evaluateAll((rows) => rows.map((row) => row.getAttribute("data-status")))
      assert.deepEqual(statusesShown, ["done", "skipped", "pending"])
      const skippedText = await panel
        .locator('[data-slot="plan-step"][data-status="skipped"]')
        .innerText()
      assert.ok(skippedText.includes("The test already names it"))

      await window.page.keyboard.press("Escape")
      await panel.waitFor({ state: "detached", timeout: STEP_MS })
      assert.equal(await pill.evaluate((node) => node === document.activeElement), true)

      await pill.hover({ timeout: STEP_MS })
      await tray
        .locator('[data-slot="tray-item"][data-value="plan"] [data-slot="tray-remove"]')
        .click({ timeout: STEP_MS })
      await pill.waitFor({ state: "detached", timeout: STEP_MS })
      await tray.waitFor({ state: "hidden", timeout: STEP_MS })

      const { conversationId: otherId } = await seedConversation(
        client,
        (otherTurn) => kiro.queueTurn(otherTurn),
        "kiro",
        "other conversation to visit away from plan",
        abort,
      )
      await openChat(window.page, otherId)
      await openChat(window.page, conversationId)
      await pill.waitFor({ state: "visible", timeout: STEP_MS })
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
