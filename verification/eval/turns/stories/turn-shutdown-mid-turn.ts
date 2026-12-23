import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, seedConversation, sendFromDock } from "../turns.ts"

export default story(
  {
    rule: "TURN-004",
    scenario: "shutdown-mid-turn",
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
      "seed mid-turn restart conversation",
      abort,
    )

    const prompt = "turn interrupted by gateway shutdown"
    let seen: ReadonlySet<string>
    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Pausing."] }, { do: "wait-cancel" }],
      })
      seen = await sendFromDock(client, conversationId, dock, prompt)
      await window.page.getByText("Pausing.").first().waitFor({ timeout: STEP_MS })
      await waitFor(
        async () => {
          const view = await client.calls.sessions.get({ conversationId })
          return view.messages.find(
            (each) =>
              !seen.has(each.executionId) &&
              each.userText === prompt &&
              each.status === "running",
          )
        },
        (turn) => turn !== undefined,
        abort,
        "mid-turn message to be running before restart",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }

    await world.server.restart()
    const restarted = await people.owner.app()
    const resumed = await waitFor(
      async () => {
        const view = await restarted.calls.sessions.get({ conversationId })
        return view.messages.find(
          (each) =>
            !seen.has(each.executionId) &&
            each.retried === true &&
            each.userText === prompt &&
            each.status === "completed",
        )
      },
      (turn) => turn !== undefined,
      abort,
      "cut-off turn to be resumed and completed after gateway restart",
    )
    assert.ok(resumed)

    const afterWindow = await people.owner.window("chromium")
    try {
      await openChat(afterWindow.page, conversationId)
      await afterWindow.page.getByText(prompt).first().waitFor({ timeout: STEP_MS })
      await afterWindow.page
        .getByText("Mock reply.")
        .first()
        .waitFor({ timeout: STEP_MS })
      await waitFor(
        () => afterWindow.page.locator('[data-role="user"] [data-retry]').count(),
        (count) => count > 0,
        abort,
        "resumed turn to show retry caption",
      )
      const bubbles = await afterWindow.page
        .locator('[data-role="user"] .workspace-bubble')
        .allInnerTexts()
      assert.equal(
        bubbles.some((said) =>
          /^\[(Nessa restarted|Your last turn|This message did not reach)/.test(said),
        ),
        false,
      )
      assert.deepEqual(afterWindow.errors(), [])
    } finally {
      await afterWindow.close()
    }
  },
)
