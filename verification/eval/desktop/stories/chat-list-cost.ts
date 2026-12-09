import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"

const SESSION_LIST_ROW = ".workspace-list [data-session-row]"
const SEEDED_COUNT = 10
const OPEN_CYCLES = 6

export default story(
  {
    rule: "LISTCOST-001",
    scenario: "chat-list-websocket-frame-ledger-and-bounded-open-traffic",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })

    const ids: string[] = []
    for (let i = 0; i < SEEDED_COUNT; i += 1) {
      ids.push(randomUUID())
    }
    await Promise.all(
      ids.map(async (conversationId, index) => {
        await client.conversation.create({ conversationId, agent: agent.kind })
        await client.conversation.submit(
          client.conversation.prepare(
            conversationId,
            `chat list cost session ${index + 1}`,
          ),
        )
      }),
    )
    await waitFor(
      async () => {
        const listed = await client.conversation.list({})
        return ids.every((id) =>
          listed.conversations.some((each) => each.conversationId === id),
        )
      },
      (ready) => ready,
      abort,
      "all seeded conversations to list on gateway",
    )

    const endpoint = served.url.replace(/^http/, "ws")
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for chat list cost check")

    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } })
    const pageErrors: string[] = []
    const sentMethods = new Map<string, number>()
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
            if (frame.method) {
              sentMethods.set(frame.method, (sentMethods.get(frame.method) ?? 0) + 1)
            }
          } catch {
            return
          }
        })
      })

      await page.goto(`${origin}/desktop.html`)
      await waitFor(
        () => page.locator(SESSION_LIST_ROW).count(),
        (count) => count >= SEEDED_COUNT,
        abort,
        "seeded list rows to render",
      )

      const listRequestsBefore = sentMethods.get("conversation.list") ?? 0
      for (let i = 0; i < OPEN_CYCLES; i += 1) {
        const targetId = ids[i]
        const row = chatRow(page, targetId).first()
        await row.click()
        await waitFor(
          () => page.getByText(`chat list cost session ${i + 1}`).count(),
          (count) => count > 0,
          abort,
          `opened conversation ${i + 1} to display its prompt`,
        )
      }
      const listRequestsAfter = sentMethods.get("conversation.list") ?? 0
      assert.ok(
        listRequestsAfter - listRequestsBefore <= 2,
        `switching between ${OPEN_CYCLES} chats triggered ${listRequestsAfter - listRequestsBefore} extra conversation.list requests`,
      )
      assert.deepEqual(
        pageErrors,
        [],
        `unexpected chat-list-cost errors: ${pageErrors.join("; ")}`,
      )
    } finally {
      await context.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
