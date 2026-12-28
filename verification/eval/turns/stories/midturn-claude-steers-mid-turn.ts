import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "MIDTURN-002",
    scenario: "claude-steers-mid-turn",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed claude-steer conversation",
      abort,
    )

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    const waiting = "Working until stopped."
    await claude.queueTurn({
      steps: [{ do: "text", chunks: [waiting] }, { do: "wait-cancel" }],
    })
    const firstPrompt = "long turn to steer on claude"
    const seen = await sendFromDock(client, conversationId, dock, firstPrompt)
    await window.page.getByText(waiting).first().waitFor({ timeout: STEP_MS })

    const stopButton = dock.getByRole("button", { name: "Stop", exact: true })
    await stopButton.waitFor({ state: "visible", timeout: STEP_MS })

    const steerText = "claude mid-turn steer message"
    const box = dock.locator("[data-composer-field]")
    await box.fill(steerText)
    await box.press("Enter")
    await window.page
      .getByText(`Steered: ${steerText}`)
      .first()
      .waitFor({ timeout: STEP_MS })

    await stopButton.click({ timeout: STEP_MS })
    const stopped = await waitForTurn(
      client,
      conversationId,
      seen,
      firstPrompt,
      abort,
      "steered claude turn to cancel on Stop",
    )
    assert.equal(stopped.turn.status, "cancelled")

    const nextReply = "Answered cleanly after claude steer stop."
    await claude.queueTurn({
      steps: [{ do: "text", chunks: [nextReply] }, { do: "end" }],
    })
    const nextPrompt = "next message after claude steer stop"
    const seenNext = await sendFromDock(client, conversationId, dock, nextPrompt)
    const next = await waitForTurn(
      client,
      conversationId,
      seenNext,
      nextPrompt,
      abort,
      "next turn after claude steer stop to complete",
    )
    assert.equal(next.turn.status, "completed")
    assert.ok(replyText(next.turn).includes(nextReply))
    await window.page.getByText(nextReply).first().waitFor({ timeout: STEP_MS })

    const workspaceText = await window.page.locator("[data-workspace]").innerText()
    assert.equal(workspaceText.includes("After Stop:"), false)
    assert.equal(workspaceText.includes("Detached:"), false)
    assert.deepEqual(window.errors(), [])
  },
)
