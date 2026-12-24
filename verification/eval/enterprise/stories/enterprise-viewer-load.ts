import assert from "node:assert/strict"
import { gateway, mock, story, waitFor, type Window } from "../../src/index.ts"

const VIEWERS = 3
const SAMPLES = 3
const UI_TIMEOUT_MS = 20_000

export default story(
  {
    rule: "ENTLOAD-001",
    scenario: "gateway-multi-viewer-delivery-under-load",
    needs: ["world.local", "world.window.chromium", "people.window", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, seed, abort }) => {
    const client = await people.owner.app()
    const viewers: Window[] = []
    const consoleErrors: string[] = []
    try {
      const codex = world.agent("codex")
      const created = await client.conversation.create({ agent: "codex" })
      const conversationId = created.conversationId
      const opener = `viewer-load-open-${seed}`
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
        "opening viewer-load turn to complete",
      )

      for (let index = 0; index < VIEWERS; index += 1) {
        const win = await people.owner.window("chromium")
        win.page.on("console", (message) => {
          if (message.type() === "error") consoleErrors.push(message.text())
        })
        viewers.push(win)
      }

      for (const win of viewers) {
        const row = win.page.locator(`[data-session-row="${conversationId}"]`).first()
        await waitFor(
          async () => (await row.count()) > 0 && (await row.isVisible()),
          (visible) => visible,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          `viewer to list conversation ${conversationId}`,
        )
        await row.click({ timeout: UI_TIMEOUT_MS })
      }

      const sender = viewers[0]!
      const focusedPane = () => sender.page.locator("[data-pane-key][data-pane-focused]")

      for (let sample = 0; sample < SAMPLES; sample += 1) {
        const prompt = `viewer-load-${seed}-${sample}`
        const reply = `viewer-reply-${seed}-${sample}`
        await codex.queueTurn({
          steps: [{ do: "text", chunks: [reply] }, { do: "end" }],
        })
        const field = focusedPane().locator("[data-composer-field]").first()
        await waitFor(
          async () => (await field.count()) > 0 && (await field.isVisible()),
          (ready) => ready,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "sender composer textarea to be visible",
        )
        await field.fill(prompt)
        await focusedPane()
          .getByRole("button", { name: "Send", exact: true })
          .click({ timeout: UI_TIMEOUT_MS })

        await Promise.all(
          viewers.map(async (win, viewerIndex) => {
            const transcript = win.page.locator(".workspace-transcript")
            await waitFor(
              async () => {
                if ((await transcript.count()) === 0) return false
                const text = await transcript.first().textContent()
                return Boolean(text && text.includes(reply))
              },
              (shown) => shown,
              AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
              `viewer ${viewerIndex} to render ${reply}`,
            )
          }),
        )
      }

      for (const win of viewers) {
        assert.deepEqual(win.errors(), [], "viewer had no page errors")
      }
      assert.deepEqual(consoleErrors, [], "viewers had no console errors")
    } finally {
      for (const win of viewers) await win.close().catch(() => {})
      client.close()
    }
  },
)
