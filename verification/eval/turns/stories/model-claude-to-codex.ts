import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat, pickModel } from "../pages/chat.ts"
import {
  assertHandoff,
  promptFrames,
  seedSelection,
  sendSelection,
} from "../pages/model-selection.ts"

export default story(
  {
    rule: "MODEL-033",
    scenario: "s14-handoff-applied",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "world.window.chromium",
      "world.window.webkit",
    ],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), codex: mock.codex() },
    },
  },
  async (context) => {
    for (const engine of ["chromium", "webkit"] as const) {
      const selection = await seedSelection(context, "claude", "codex")
      const priorPrompts = (await promptFrames(selection.destination)).length
      const window = await context.people.owner.window(engine)
      const { page } = window
      try {
        let releaseSwitch: (() => void) | undefined
        let releaseSend: (() => void) | undefined
        await page.routeWebSocket(
          /\/(?:browser\/session|connection)(?:\?|$)/,
          (socket) => {
            const server = socket.connectToServer()
            socket.onMessage((raw) => {
              const frame = JSON.parse(String(raw))
              if (frame.params?.sessionId === selection.sessionId) {
                if (frame.method === "sessions.setAgent") {
                  releaseSwitch = () => server.send(raw)
                  return
                }
                if (frame.method === "sessions.send") {
                  releaseSend = () => server.send(raw)
                  return
                }
              }
              server.send(raw)
            })
          },
        )
        await page.reload({ waitUntil: "domcontentloaded" })
        const dock = await openChat(page, selection.sessionId)
        const preview = dock.locator(chat.pendingModelSwitch)
        await pickModel(page, dock, selection.target.displayName)
        await preview.waitFor({ state: "visible" })
        const previewText = await preview.innerText()
        assert.ok(previewText.includes(selection.current.displayName))
        assert.ok(previewText.includes(selection.target.displayName))
        assert.equal(await preview.locator("svg").count(), 2)
        assert.equal(
          await preview.evaluate((row) => row.scrollWidth - row.clientWidth),
          0,
        )
        const before = await selection.client.sessions.get({
          sessionId: selection.sessionId,
        })
        assert.equal(before.model, selection.current.modelId)
        assert.equal(before.handoffs.length, 0)
        assert.equal(releaseSwitch, undefined)
        await pickModel(page, dock, selection.current.displayName)
        await preview.waitFor({ state: "detached" })
        const pending = sendSelection(selection, page)
        void pending.catch(() => {})
        const pane = page.locator(chat.focusedPane)
        const message = pane.getByText("What did I ask you to remember?", { exact: true })
        const orRefused = <Held>(held: Promise<Held>) =>
          Promise.race([
            held,
            pending.then(() => assert.fail("the message completed before it was sent")),
          ])
        const switchNow = await orRefused(
          waitFor(() => releaseSwitch, Boolean, context.abort, "held switch"),
        )
        await message.waitFor({ state: "visible", timeout: 1000 })
        const switching = pane.locator(chat.switchingModel)
        assert.ok((await switching.innerText()).includes(selection.target.displayName))
        assert.equal(await switching.locator("svg").count(), 1)
        assert.equal(await preview.count(), 0)
        const pendingLine = await switching.boundingBox()
        const pendingBubble = await message.boundingBox()
        assert.ok(
          pendingLine &&
            pendingBubble &&
            pendingLine.y + pendingLine.height <= pendingBubble.y,
        )
        assert.ok(switchNow)
        switchNow()
        const sendNow = await orRefused(
          waitFor(() => releaseSend, Boolean, context.abort, "held send after switch"),
        )
        assert.equal(await message.count(), 1)
        const dividerLine = pane.locator(chat.handoffLine)
        await dividerLine.waitFor({ state: "visible" })
        assert.equal(await preview.count(), 0)
        assert.equal(await switching.count(), 0)
        assert.equal(await dividerLine.locator("svg").count(), 1)
        assert.ok(sendNow)
        sendNow()
        const view = await pending
        await assertHandoff(selection, page, view, priorPrompts)
        await message.waitFor()
        const divider = await dividerLine.boundingBox()
        const bubble = await message.boundingBox()
        assert.ok(divider && bubble && divider.y + divider.height <= bubble.y)
        assert.deepEqual(window.errors(), [])
      } finally {
        await window.close()
      }
    }
  },
)
