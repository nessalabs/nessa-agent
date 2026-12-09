import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, sendFromDock, waitForTurn } from "../turns.ts"

const WAITING_TEXT = "working until stopped"
const AFTER_STOP_REPLY = "answered after stop"

export default story(
  {
    rule: "TURN-003",
    scenario: "stop-running-turn",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const created = await client.conversation.create({ agent: "codex" })
    const conversationId = created.conversationId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["seed reply"] }, { do: "end" }],
    })
    const seedText = "seed turn before stop"
    await client.conversation.submit(
      client.conversation.prepare(conversationId, seedText),
    )
    const seed = await waitForTurn(
      client,
      conversationId,
      new Set(),
      seedText,
      abort,
      "the seed turn to complete",
    )
    assert.equal(seed.turn.status, "completed")

    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, conversationId)

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: [WAITING_TEXT] }, { do: "wait-cancel" }],
    })
    const stopPrompt = "turn to stop"
    const seenBeforeStop = await sendFromDock(client, conversationId, dock, stopPrompt)
    await window.page.getByText(WAITING_TEXT).first().waitFor({ timeout: STEP_MS })

    const stopButton = dock.getByRole("button", { name: "Stop" })
    await stopButton.waitFor({ state: "visible", timeout: STEP_MS })
    await waitFor(
      async () =>
        (await window.page.locator(".workspace-shimmer[data-working]").count()) > 0,
      (shimmering) => shimmering,
      abort,
      "the working shimmer indicator to appear while the turn runs",
    )
    assert.equal(
      await window.page.locator('.workspace-status[data-status="running"]').count(),
      0,
    )

    await stopButton.click({ timeout: STEP_MS })
    const stopped = await waitForTurn(
      client,
      conversationId,
      seenBeforeStop,
      stopPrompt,
      abort,
      "the stopped turn to settle cancelled",
    )
    assert.equal(stopped.turn.status, "cancelled")

    await window.page
      .locator('[data-turn-terminal="cancelled"]')
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })
    await waitFor(
      async () =>
        (await window.page.locator(".workspace-shimmer[data-working]").count()) === 0,
      (idle) => idle,
      abort,
      "the working shimmer indicator to clear after Stop",
    )
    await waitFor(
      async () => (await dock.getByRole("button", { name: "Send" }).count()) > 0,
      (shown) => shown,
      abort,
      "Stop to turn back into Send",
    )

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: [AFTER_STOP_REPLY] }, { do: "end" }],
    })
    const nextPrompt = "message after stop"
    const seenBeforeNext = await sendFromDock(client, conversationId, dock, nextPrompt)
    const next = await waitForTurn(
      client,
      conversationId,
      seenBeforeNext,
      nextPrompt,
      abort,
      "the next turn after Stop to complete",
    )
    assert.equal(next.turn.status, "completed")
    await window.page.getByText(AFTER_STOP_REPLY).first().waitFor({ timeout: STEP_MS })
    assert.deepEqual(window.errors(), [])
  },
)
