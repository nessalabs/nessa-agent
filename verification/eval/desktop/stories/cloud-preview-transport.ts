import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { createServer } from "node:http"
import { once } from "node:events"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const PANE_ACTIONS = 'button[aria-label="Pane Actions"]'
const ADDRESS_BAR = 'button[aria-label="Web address"]'
const ADDRESS_FIELD = 'input[aria-label="Web address"]'

export default story(
  {
    rule: "CLOUDPREV-001",
    scenario: "preview-conversation-streams-and-cleans-up-on-delete",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, agents, abort }) => {
    const marker = randomUUID()
    const server = createServer((_req, res) => {
      res.writeHead(200, { "Content-Type": "text/html" })
      res.end(`<h1>Cloud preview fixture</h1><p>${marker}</p>`)
    })
    server.listen(0, "127.0.0.1")
    await once(server, "listening")
    const address = server.address()
    assert.ok(address && typeof address === "object")
    const previewUrl = `http://127.0.0.1:${address.port}/`

    const window = await people.owner.window("chromium", { host: "desktop" })
    const client = await people.owner.app()
    const { page } = window
    await page.evaluate(() => {
      const host = window as unknown as Record<string, unknown>
      let url = ""
      host.__fakeBrowser = (_key: string, action: { kind: string; url?: string }) => {
        if (action.kind === "close" || action.kind === "place")
          return Promise.resolve(null)
        url = action.url ?? url
        return Promise.resolve({
          url,
          favicon: null,
          faviconSettled: true,
          title: null,
          color: null,
          audible: false,
          snapshot: null,
          canGoBack: false,
          canGoForward: false,
        })
      }
    })
    const chatId = randomUUID()

    try {
      await newChat(client, { conversationId: chatId, agent: "codex" })
      await agents.codex.queueTurn({
        steps: [
          { do: "text", chunks: [`Preview ready at ${previewUrl}`] },
          { do: "end" },
        ],
      })
      await sendText(client, chatId, "start preview")
      await waitFor(
        async () => {
          const view = await client.calls.sessions.get({ conversationId: chatId })
          return view.messages.some(
            (msg) => msg.userText === "start preview" && msg.status === "completed",
          )
        },
        (done) => done,
        abort,
        "preview conversation turn to complete",
      )

      const row = chatRow(page, chatId).first()
      await waitFor(
        () => row.count(),
        (count) => count === 1,
        abort,
        "preview conversation row to appear in sidebar",
      )
      await row.click()

      const menu = page.locator(PANE_ACTIONS).first()
      await waitFor(
        () => menu.count(),
        (count) => count === 1,
        abort,
        "Pane Actions button to render",
      )
      await menu.click()
      const openBrowser = page.getByRole("menuitem", { name: /Open Browser Tab/ })
      await waitFor(
        () => openBrowser.count(),
        (count) => count === 1,
        abort,
        "Open Browser Tab menu item to render",
      )
      await openBrowser.click()

      const bar = page.locator(ADDRESS_BAR).first()
      const field = page.locator(ADDRESS_FIELD).first()
      await waitFor(
        () => field.evaluateAll(([input]) => input === document.activeElement),
        (focused) => focused,
        abort,
        "browser tab to open with the caret in its address",
      )
      await waitFor(
        () => page.getByRole("menu").count(),
        (count) => count === 0,
        abort,
        "Pane Actions menu to close",
      )
      assert.equal(
        await field.count(),
        1,
        "closing the menu left the address being edited",
      )
      await field.fill(previewUrl)
      await field.press("Enter")
      await waitFor(
        async () =>
          (await bar.count()) > 0 ? ((await bar.getAttribute("data-url")) ?? "") : "",
        (value) => value.includes(`127.0.0.1:${address.port}`),
        abort,
        "browser tab address bar to hold submitted preview URL",
      )

      await client.calls.sessions.delete({ conversationId: chatId })
      await waitFor(
        () => chatRow(page, chatId).count(),
        (count) => count === 0,
        abort,
        "deleted preview conversation row to disappear from sidebar",
      )
    } finally {
      server.close()
    }

    assert.deepEqual(window.errors(), [])
  },
)
