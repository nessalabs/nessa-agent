import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, replyText, sendFromDock, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const STREAM_WORDS = 520
const STREAM_PREFIX = "stream-begin "
const STREAM_END = "stream-finished-marker"
const STREAM_HOLD_MS = 8_000

function streamWord(index: number): string {
  return ` word-${String(index).padStart(4, "0")}-segment-payload-text`
}

export default story(
  {
    rule: "TURN-008",
    scenario: "reply-whole-live-and-reread",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const created = await newChat(client, { agent: "codex" })
    const conversationId = created.conversationId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["seed reply"] }, { do: "end" }],
    })
    const seedText = "seed turn before stream"
    await sendText(client, conversationId, seedText)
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

    const chunks = [
      STREAM_PREFIX,
      ...Array.from({ length: STREAM_WORDS }, (_, index) => streamWord(index)),
    ]
    const lastWord = streamWord(STREAM_WORDS - 1).trim()
    const whole = `${chunks.join("")} ${STREAM_END}`

    await world.agent("codex").queueTurn({
      steps: [
        { do: "text", chunks },
        { do: "pause", ms: STREAM_HOLD_MS },
        { do: "text", chunks: [` ${STREAM_END}`] },
        { do: "end" },
      ],
    })
    const streamPrompt = "stream over 512 chunks and 16 KB"
    const seenBeforeStream = await sendFromDock(
      client,
      conversationId,
      dock,
      streamPrompt,
    )

    await window.page.getByText(lastWord).first().waitFor({ timeout: STEP_MS })
    const textBeforeEnd = await window.page.locator("body").innerText()
    assert.ok(
      !textBeforeEnd.includes(STREAM_END),
      "the newest streamed words must be drawn before the turn finishes",
    )

    const toggleKey = process.platform === "darwin" ? "Meta+b" : "Control+b"
    await window.page.keyboard.press(toggleKey)
    await waitFor(
      async () => (await window.page.locator('[data-sidebar="closed"]').count()) > 0,
      (closed) => closed,
      abort,
      "the sidebar to close",
    )
    await window.page.getByText(lastWord).first().waitFor({ timeout: STEP_MS })

    await window.page.keyboard.press(toggleKey)
    await waitFor(
      async () => (await window.page.locator('[data-sidebar="open"]').count()) > 0,
      (open) => open,
      abort,
      "the sidebar to reopen",
    )
    await window.page.getByText(lastWord).first().waitFor({ timeout: STEP_MS })

    const settled = await waitForTurn(
      client,
      conversationId,
      seenBeforeStream,
      streamPrompt,
      abort,
      "the streamed turn to complete",
    )
    assert.equal(settled.turn.status, "completed")
    await window.page.getByText(STREAM_END).first().waitFor({ timeout: STEP_MS })

    const reread = await client.calls.sessions.get({ conversationId })
    const answer = reread.messages.find(
      (each) => each.executionId === settled.turn.executionId,
    )
    assert.ok(answer, "the streamed turn must be present on a fresh read")
    assert.equal(replyText(answer), whole)
    assert.ok(
      (answer.parts?.length ?? 0) <= 4,
      `the reply had ${answer.parts?.length ?? 0} parts, expected <= 4`,
    )
    assert.deepEqual(window.errors(), [])
  },
)
