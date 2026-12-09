import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  replyText,
  seedConversation,
  sendFromDock,
  setReviewWaitSeconds,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "REVIEW-003",
    scenario: "review-deadline-auto-settles",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    setReviewWaitSeconds(world.gateway.namespace, 8)
    await world.server.restart()

    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed review deadline chat",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: "Run timed command",
            kind: "execute",
            rawInput: { command: "echo timed" },
            allow: [{ do: "text", chunks: ["Allowed before deadline."] }, { do: "end" }],
            deny: [{ do: "text", chunks: ["Denied at deadline."] }, { do: "end" }],
          },
        ],
      })
      const prompt = "trigger review that settles at its deadline"
      const seen = await sendFromDock(client, conversationId, dock, prompt)

      const card = window.page.locator(`${chat.focusedPane} ${chat.approvalCard}`).first()
      const deadline = card.locator(".workspace-approval-deadline")
      const readSeconds = async () => {
        if ((await deadline.count()) === 0) return null
        const text =
          (await deadline.textContent({ timeout: 1_000 }).catch(() => "")) ?? ""
        const match = /(\d+)s/.exec(text)
        return match ? Number(match[1]) : null
      }
      const firstSeconds = await waitFor(
        readSeconds,
        (seconds) => seconds !== null && seconds > 0,
        abort,
        "approval card deadline countdown to appear",
      )
      assert.ok(firstSeconds !== null && firstSeconds > 0)
      assert.equal(
        await deadline
          .getAttribute("data-deadline", { timeout: 1_000 })
          .catch(() => null),
        "deny",
      )
      await waitFor(
        readSeconds,
        (seconds) => seconds !== null && seconds < firstSeconds,
        abort,
        "approval card deadline countdown to tick down",
      )

      const { view, turn } = await waitForTurn(
        client,
        conversationId,
        seen,
        prompt,
        abort,
        "unanswered review turn to settle at its deadline",
      )
      assert.equal(turn.status, "completed")
      assert.equal(view.permissions.length, 0)
      assert.ok(replyText(turn).includes("Denied at deadline."))
      await waitFor(
        async () => (await card.count()) === 0,
        (gone) => gone,
        abort,
        "approval card to detach after deadline settlement",
      )
      await waitFor(
        async () =>
          (await window.page
            .locator(chat.focusedPane)
            .textContent({ timeout: 1_000 })
            .catch(() => "")) ?? "",
        (text) => text.includes("Denied at deadline."),
        abort,
        "denied-at-deadline reply to appear in transcript",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
