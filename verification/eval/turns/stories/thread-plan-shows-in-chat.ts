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

const FINAL_PENDING = [
  "Write the fix",
  "Run the narrow test",
  "Run the whole file",
  "Check the other callers",
  "Write the summary",
]

const LONG_REPLY = Array.from(
  { length: 60 },
  (_, line) => `\n\nLine ${line + 1} of what the agent found while it worked.`,
)

export default story(
  {
    rule: "THREAD-010",
    scenario: "plan-shows-in-chat",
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
      "seed plan conversation",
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
                  ...FINAL_PENDING.map((text) => ({ text, status: "pending" })),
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
              ...LONG_REPLY,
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
        ["done", "skipped", ...FINAL_PENDING.map(() => "pending")],
      )
      assert.ok(view.plan?.version.startsWith(`${turn.executionId}/`))

      const pane = window.page.locator(chat.focusedPane)
      const card = pane.locator("[data-plan-in-chat]")
      await card.waitFor({ state: "attached", timeout: STEP_MS })
      const shownStatuses = () =>
        card
          .locator('[data-slot="plan-step"]')
          .evaluateAll((rows) => rows.map((row) => row.getAttribute("data-status")))
      assert.deepEqual(await shownStatuses(), [
        "skipped",
        "pending",
        "pending",
        "pending",
        "pending",
      ])
      assert.ok(
        (
          await card.locator('[data-slot="plan-step"][data-status="skipped"]').innerText()
        ).includes("The test already names it"),
      )
      const more = card.getByRole("button", { name: "Show 2 more" })
      await more.click({ timeout: STEP_MS })
      assert.deepEqual(await shownStatuses(), [
        "done",
        "skipped",
        "pending",
        "pending",
        "pending",
        "pending",
        "pending",
      ])
      await card.getByRole("button", { name: "Show less" }).click({ timeout: STEP_MS })
      assert.equal(await card.locator('[data-slot="plan-step"]').count(), 5)
      for (const call of calls) {
        assert.equal(
          await pane
            .locator(`[data-slot="tool-trace-step"][data-tool-id="${call.toolId}"]`)
            .count(),
          0,
        )
      }

      const tray = pane.locator("[data-workspace-tray]")
      const pill = tray.locator(
        '[data-slot="tray-item"][data-value="plan"] [data-slot="tray-pill"]',
      )
      const transcript = pane.locator(".workspace-transcript")
      const cardInTranscript = async () => {
        const cardBox = await card.boundingBox()
        const frame = await transcript.boundingBox()
        return (
          cardBox !== null &&
          frame !== null &&
          cardBox.y >= frame.y - 1 &&
          cardBox.y + cardBox.height <= frame.y + frame.height + 1
        )
      }
      await transcript.evaluate((node) => {
        node.scrollTop = node.scrollHeight
      })
      await waitFor(
        () => cardInTranscript(),
        (inside) => inside,
        abort,
        "the plan card to sit inside the transcript",
      )
      await window.page.waitForTimeout(300)
      assert.equal(await pill.count(), 0)

      await kiro.queueTurn({
        steps: [
          { do: "text", chunks: ["Second turn, no plan.", ...LONG_REPLY, ...LONG_REPLY] },
          { do: "end" },
        ],
      })
      const secondPrompt = "keep going without a plan"
      const secondSeen = await sendFromDock(client, conversationId, dock, secondPrompt)
      await waitForTurn(
        client,
        conversationId,
        secondSeen,
        secondPrompt,
        abort,
        "turn without a plan to complete",
      )
      await transcript.evaluate((node) => {
        node.scrollTop = node.scrollHeight
      })
      await pill.waitFor({ state: "visible", timeout: STEP_MS })
      await waitFor(
        async () =>
          (await pill.count()) > 0
            ? (await pill.innerText({ timeout: 1_000 }).catch(() => ""))
                .replace(/\s+/g, " ")
                .trim()
            : null,
        (label) => label === "Plan 2/7",
        abort,
        "Plan pill to show 2/7 once the plan scrolled away",
      )
      const composer = pane.locator(".desktop-composer").first()
      const middle = async (target: typeof pill) => {
        const box = await target.boundingBox()
        assert.ok(box)
        return box.x + box.width / 2
      }
      assert.ok(Math.abs((await middle(pill)) - (await middle(composer))) <= 2)
      assert.equal(
        await pill.locator('[data-slot="plan-step-glyph"]').getAttribute("data-status"),
        "pending",
      )
      assert.equal(
        await tray
          .locator('[data-slot="composer-tray-trailing"] .workspace-jump')
          .count(),
        1,
      )

      await pill.click({ timeout: STEP_MS })
      await waitFor(
        async () => {
          const before = await transcript.evaluate((node) => node.scrollTop)
          await window.page.waitForTimeout(150)
          const after = await transcript.evaluate((node) => node.scrollTop)
          const cardBox = await card.boundingBox()
          const frame = await transcript.boundingBox()
          return (
            before === after &&
            cardBox !== null &&
            frame !== null &&
            cardBox.y >= frame.y - 1 &&
            cardBox.y + cardBox.height <= frame.y + frame.height + 1
          )
        },
        (landed) => landed,
        abort,
        "the plan to be brought fully into view and the scroll to stop",
      )
      await pill.waitFor({ state: "detached", timeout: STEP_MS })
      assert.equal(await tray.getByRole("dialog", { name: "Plan" }).count(), 0)
      assert.equal(await card.evaluate((node) => node === document.activeElement), true)

      await transcript.evaluate((node) => {
        node.scrollTop = node.scrollHeight
      })
      await pill.waitFor({ state: "visible", timeout: STEP_MS })
      await pill.hover({ timeout: STEP_MS })
      await tray
        .locator('[data-slot="tray-item"][data-value="plan"] [data-slot="tray-remove"]')
        .click({ timeout: STEP_MS })
      await pill.waitFor({ state: "detached", timeout: STEP_MS })

      const { conversationId: otherId } = await seedConversation(
        client,
        (otherTurn) => kiro.queueTurn(otherTurn),
        "kiro",
        "other conversation to visit away from plan",
        abort,
      )
      await openChat(window.page, otherId)
      const back = await openChat(window.page, conversationId)
      await pill.waitFor({ state: "visible", timeout: STEP_MS })

      await kiro.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Update plan (newer turn)",
            call: {
              server: "nessa-agents",
              tool: "update_plan",
              arguments: {
                steps: [
                  { text: "Read the failing test", status: "done" },
                  { text: "Ship the fix", status: "done" },
                ],
              },
            },
          },
          { do: "text", chunks: ["Third turn set a newer plan."] },
          { do: "end" },
        ],
      })
      const thirdPrompt = "finish the plan"
      const thirdSeen = await sendFromDock(client, conversationId, back, thirdPrompt)
      const third = await waitForTurn(
        client,
        conversationId,
        thirdSeen,
        thirdPrompt,
        abort,
        "turn with a newer plan to complete",
      )
      assert.ok(third.view.plan?.version.startsWith(`${third.turn.executionId}/`))
      await waitFor(
        async () =>
          (await card.count()) === 1 && (await card.innerText()).includes("Ship the fix"),
        (moved) => moved,
        abort,
        "the newer turn's plan to replace the old card",
      )
      assert.equal(await pane.locator("[data-plan-in-chat]").count(), 1)
      const thirdText = pane.getByText("Third turn set a newer plan.")
      const textBox = await thirdText.boundingBox()
      const cardBox = await card.boundingBox()
      assert.ok(textBox && cardBox && cardBox.y > textBox.y)
      await waitFor(
        () => cardInTranscript(),
        (inside) => inside,
        abort,
        "the newer plan card to sit inside the transcript",
      )
      await window.page.waitForTimeout(300)
      assert.equal(await pill.count(), 0)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
