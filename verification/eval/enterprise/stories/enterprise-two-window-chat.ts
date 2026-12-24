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
    const client = await people.owner.app()
    let windowA: Window | undefined
    let windowB: Window | undefined
    try {
      const codex = world.agent("codex")
      const created = await client.conversation.create({ agent: "codex" })
      const conversationId = created.conversationId
      const opener = `two-window-open-${seed}`
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [opener] }, { do: "end" }],
      })
      await client.conversation.submit(
        client.conversation.prepare(conversationId, opener),
      )
      await waitFor(
        async () =>
          (await client.conversation.read(conversationId)).messages.some(
            (each) => each.status === "completed",
          ),
        (done) => done,
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "opening two-window turn to complete",
      )

      const consoleErrorsA: string[] = []
      const consoleErrorsB: string[] = []
      const pageErrorsA: string[] = []
      const pageErrorsB: string[] = []
      const gatewayOrigin = new URL(world.gateway!.url).origin
      let restarting = false

      const isExpectedRestartNetworkError = (text: string) =>
        (text.includes("ERR_CONNECTION_REFUSED") ||
          text.includes("ERR_CONNECTION_RESET")) &&
        (text.includes("/browser/session") || text.includes(`${gatewayOrigin}/assets/`))

      const formatConsoleError = (message: {
        text(): string
        location(): { url: string }
      }) => {
        const url = message.location().url
        const text = message.text()
        return url && text.startsWith("Failed to load resource:")
          ? `${text} (${url})`
          : text
      }

      windowA = await people.owner.window("chromium")
      windowA.page.on("pageerror", (error) => {
        pageErrorsA.push(error.message)
      })
      windowA.page.on("console", (message) => {
        if (message.type() !== "error") return
        const formatted = formatConsoleError(message)
        if (restarting && isExpectedRestartNetworkError(formatted)) return
        consoleErrorsA.push(formatted)
      })
      windowB = await people.owner.window("chromium")
      windowB.page.on("pageerror", (error) => {
        pageErrorsB.push(error.message)
      })
      windowB.page.on("console", (message) => {
        if (message.type() !== "error") return
        const formatted = formatConsoleError(message)
        if (restarting && isExpectedRestartNetworkError(formatted)) return
        consoleErrorsB.push(formatted)
      })
      await openConversationInWindow(windowA, conversationId, abort)
      await openConversationInWindow(windowB, conversationId, abort)

      const sendFromA = async (text: string) => {
        const focused = windowA!.page.locator("[data-pane-key][data-pane-focused]")
        const field = focused.locator("[data-composer-field]").first()
        await waitFor(
          async () => (await field.count()) > 0 && (await field.isVisible()),
          (visible) => visible,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "window A composer textarea",
        )
        await field.fill(text)
        const sendButton = focused.getByRole("button", { name: "Send", exact: true })
        await waitFor(
          async () => (await sendButton.count()) > 0 && (await sendButton.isEnabled()),
          (ready) => ready,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "window A Send button enabled",
        )
        await sendButton.click({ timeout: UI_TIMEOUT_MS })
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

      const watchReconnect = (win: Window) => {
        let onSocket:
          | ((ws: {
              url(): string
              once(event: "framereceived", fn: () => void): void
            }) => void)
          | undefined
        const cleanup = () => {
          if (onSocket) {
            win.page.off("websocket", onSocket)
            onSocket = undefined
          }
        }
        const promise = new Promise<void>((resolve) => {
          onSocket = (ws) => {
            if (!ws.url().includes("/browser/session")) return
            ws.once("framereceived", () => {
              cleanup()
              resolve()
            })
          }
          win.page.on("websocket", onSocket)
        })
        return { promise, cleanup }
      }
      const reconnectedA = watchReconnect(windowA)
      const reconnectedB = watchReconnect(windowB)
      let timer: ReturnType<typeof setTimeout> | undefined
      let onAbort: (() => void) | undefined
      try {
        restarting = true
        await world.server.restart()

        await Promise.race([
          Promise.all([reconnectedA.promise, reconnectedB.promise]),
          new Promise<never>((_, reject) => {
            if (abort.aborted) {
              reject(new Error("aborted while waiting for reconnect"))
              return
            }
            timer = setTimeout(
              () =>
                reject(
                  new Error("timed out waiting for windows to reconnect after restart"),
                ),
              30_000,
            )
            onAbort = () => reject(new Error("aborted while waiting for reconnect"))
            abort.addEventListener("abort", onAbort, { once: true })
          }),
        ])
      } finally {
        restarting = false
        if (timer !== undefined) clearTimeout(timer)
        if (onAbort) abort.removeEventListener("abort", onAbort)
        reconnectedA.cleanup()
        reconnectedB.cleanup()
      }

      const secondReply = `two-window-after-restart-${seed}`
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [secondReply] }, { do: "end" }],
      })
      await sendFromA(`two-window-prompt-2-${seed}`)
      await waitTranscriptShows(windowA, secondReply, abort)
      await waitTranscriptShows(windowB, secondReply, abort)

      assert.deepEqual(pageErrorsA, [], "window A pageerrors clean after restart")
      assert.deepEqual(pageErrorsB, [], "window B pageerrors clean after restart")
      assert.deepEqual(
        windowA.errors().filter((line) => !isExpectedRestartNetworkError(line)),
        [],
        "window A clean after restart",
      )
      assert.deepEqual(
        windowB.errors().filter((line) => !isExpectedRestartNetworkError(line)),
        [],
        "window B clean after restart",
      )
      assert.deepEqual(consoleErrorsA, [], "window A console clean after restart")
      assert.deepEqual(consoleErrorsB, [], "window B console clean after restart")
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
