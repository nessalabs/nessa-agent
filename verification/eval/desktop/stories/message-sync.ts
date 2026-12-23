import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { sendText } from "../../src/client-steps.ts"

const MESSAGE = ".workspace-message[data-role]"

export default story(
  {
    rule: "MSGSYNC-001",
    scenario: "live-message-sync-without-extra-subscriptions",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })

    const chatId = await createChatInWindow(
      baseWindow.page,
      client,
      agent,
      "message sync initial prompt",
      "message sync initial answer",
      abort,
    )

    const endpoint = served.url.replace(/^http/, "ws")
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for message sync check")

    const context = await browser.newContext({ viewport: { width: 1280, height: 800 } })
    const pageErrors: string[] = []
    let subscribeCalls = 0
    try {
      await context.addInitScript(gatewayHost, { endpoint, credential })
      const page = await context.newPage()
      page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`))
      page.on("console", (message) => {
        if (message.type() === "error")
          pageErrors.push(`console.error: ${message.text()}`)
      })
      page.on("websocket", (socket) => {
        socket.on("framesent", ({ payload }) => {
          try {
            const raw = typeof payload === "string" ? payload : payload.toString("utf8")
            const frame = JSON.parse(raw) as { method?: string }
            if (frame.method === "conversation.subscribe") subscribeCalls += 1
          } catch {
            return
          }
        })
      })

      await page.goto(`${origin}/desktop.html`)
      const row = chatRow(page, chatId).first()
      await waitFor(
        () => row.count(),
        (count) => count > 0,
        abort,
        "message sync chat row to appear",
      )
      await row.click()
      await waitFor(
        () => page.getByText("message sync initial answer").count(),
        (count) => count > 0,
        abort,
        "initial answer to render in transcript",
      )

      const subscribesBefore = subscribeCalls
      for (let i = 1; i <= 3; i += 1) {
        const marker = `message-sync-live-${i}`
        await agent.queueTurn({
          steps: [{ do: "text", chunks: [marker] }, { do: "end" }],
        })
        await sendText(client, chatId, `external live prompt ${i}`)
        await waitFor(
          () =>
            page.evaluate(
              ([msgSel, expected]) =>
                Array.from(document.querySelectorAll(msgSel)).some((el) =>
                  (el.textContent ?? "").includes(expected),
                ),
              [MESSAGE, marker],
            ),
          (shown) => shown,
          abort,
          `live message ${marker} to sync to open transcript`,
        )
        await waitFor(
          async () => {
            const view = await client.calls.sessions.get({ conversationId: chatId })
            return (
              view.messages.at(-1)?.status === "completed" &&
              JSON.stringify(view.messages).includes(marker)
            )
          },
          (settled) => settled,
          abort,
          `external turn ${marker} to complete on gateway`,
        )
      }

      assert.equal(
        subscribeCalls,
        subscribesBefore,
        "active live message delivery must not open additional conversation.subscribe streams",
      )
      assert.deepEqual(
        pageErrors,
        [],
        `unexpected message-sync errors: ${pageErrors.join("; ")}`,
      )
    } finally {
      await context.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
