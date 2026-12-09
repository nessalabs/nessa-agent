import assert from "node:assert/strict"
import { gateway, mock, story, waitFor, type Window } from "../../src/index.ts"

const UI_TIMEOUT_MS = 20_000

async function openConversationInWindow(
  win: Window,
  conversationId: string,
  abort: AbortSignal,
): Promise<void> {
  const row = win.page.locator(`[data-session-row="${conversationId}"]`).first()
  await waitFor(
    async () => (await row.count()) > 0 && (await row.isVisible()),
    (visible) => visible,
    AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
    `window to list conversation ${conversationId}`,
  )
  await row.click({ timeout: UI_TIMEOUT_MS })
}

async function waitTranscriptShows(
  win: Window,
  needle: string,
  abort: AbortSignal,
): Promise<void> {
  const transcript = win.page.locator(".workspace-transcript")
  await waitFor(
    async () => {
      if ((await transcript.count()) === 0) return false
      const text = await transcript.first().textContent()
      return Boolean(text && text.includes(needle))
    },
    (shown) => shown,
    AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
    `transcript to show ${JSON.stringify(needle)}`,
  )
}

export default story(
  {
    rule: "ENTLOAD-002",
    scenario: "two-window-live-chat-sync-and-reconnect",
    needs: ["world.local", "world.window.chromium", "people.window", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, seed, abort }) => {
    const client = await people.owner.client()
    let windowA: Window | undefined
    let windowB: Window | undefined
    try {
      const created = await client.conversation.create({ agent: "codex" })
      const conversationId = created.conversationId

      const consoleErrorsA: string[] = []
      const consoleErrorsB: string[] = []

      windowA = await people.owner.window("chromium")
      windowA.page.on("console", (message) => {
        if (message.type() === "error") consoleErrorsA.push(message.text())
      })
      windowB = await people.owner.window("chromium")
      windowB.page.on("console", (message) => {
        if (message.type() === "error") consoleErrorsB.push(message.text())
      })
      await openConversationInWindow(windowA, conversationId, abort)
      await openConversationInWindow(windowB, conversationId, abort)

      const codex = world.agent("codex")
      const sendFromA = async (text: string) => {
        const focused = windowA!.page.locator("[data-pane-key][data-pane-focused]")
        const field = focused.locator("textarea").first()
        await waitFor(
          async () => (await field.count()) > 0 && (await field.isVisible()),
          (visible) => visible,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "window A composer textarea",
        )
        await field.fill(text)
        await focused
          .getByRole("button", { name: "Send", exact: true })
          .click({ timeout: UI_TIMEOUT_MS })
      }

      const firstReply = `two-window-live-1-${seed}`
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [firstReply] }, { do: "end" }],
      })
      await sendFromA(`two-window-prompt-1-${seed}`)
      await waitTranscriptShows(windowA, firstReply, abort)
      await waitTranscriptShows(windowB, firstReply, abort)

      assert.deepEqual(windowA.errors(), [], "window A clean before restart")
      assert.deepEqual(windowB.errors(), [], "window B clean before restart")
      assert.deepEqual(consoleErrorsA, [], "window A console clean before restart")
      assert.deepEqual(consoleErrorsB, [], "window B console clean before restart")

      await world.server.restart()

      const secondReply = `two-window-after-restart-${seed}`
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [secondReply] }, { do: "end" }],
      })
      await sendFromA(`two-window-prompt-2-${seed}`)
      await waitTranscriptShows(windowA, secondReply, abort)
      await waitTranscriptShows(windowB, secondReply, abort)

      const isReconnectNoise = (line: string) =>
        /WebSocket|ERR_CONNECTION_REFUSED|ERR_CONNECTION_RESET/i.test(line)
      assert.deepEqual(windowA.errors(), [], "window A clean after restart")
      assert.deepEqual(windowB.errors(), [], "window B clean after restart")
      assert.deepEqual(
        consoleErrorsA.filter((line) => !isReconnectNoise(line)),
        [],
        "window A console clean after restart",
      )
      assert.deepEqual(
        consoleErrorsB.filter((line) => !isReconnectNoise(line)),
        [],
        "window B console clean after restart",
      )
    } finally {
      try {
        await windowA?.close().catch(() => {})
      } finally {
        try {
          await windowB?.close().catch(() => {})
        } finally {
          client.close()
        }
      }
    }
  },
)
