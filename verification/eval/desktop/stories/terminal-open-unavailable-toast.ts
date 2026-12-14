import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const TOAST = "[data-toasts] [data-toast]"

export default story(
  {
    rule: "TERM-002",
    scenario: "terminal-open-unavailable-raises-toast-and-logs-nothing",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()
    const consoleWarnings: string[] = []
    let openAttempts = 0

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      desktopHost: true,
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "channel.list",
        "mcpServers.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
      ],
      beforeGoto: async (page) => {
        page.on("console", (msg) => {
          if (msg.type() === "warning") consoleWarnings.push(msg.text())
        })
      },
      handle: (method) => {
        if (method === "terminal.list")
          return {
            ok: false,
            error: {
              code: "terminal_unavailable",
              message: "Terminals are not available",
            },
          }
        if (method === "terminal.open") {
          openAttempts += 1
          return {
            ok: false,
            error: {
              code: "terminal_unavailable",
              message: "Terminals are not available",
            },
          }
        }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount",
      )
      const toast = page.locator(TOAST)
      assert.equal(await toast.count(), 0)

      await page.keyboard.press("ControlOrMeta+KeyJ")
      await waitFor(
        () => toast.count(),
        (count) => count === 1,
        abort,
        "ControlOrMeta+KeyJ against a gateway without terminals to raise a failure toast",
      )
      assert.equal(openAttempts, 1)
      const title = (await toast.locator(".desktop-notice-title").innerText()).trim()
      const body = (await toast.locator(".desktop-notice-body").innerText()).trim()
      assert.equal(title, "Couldn’t open a terminal")
      assert.equal(body, "Terminals aren't available on this computer.")

      await page.keyboard.press("ControlOrMeta+KeyJ")
      await waitFor(
        () => toast.innerText(),
        (text) => /×2/.test(text),
        abort,
        "a repeated unavailable failure to fold into one toast",
      )
      assert.equal(await toast.count(), 1)
      assert.equal(openAttempts, 2)

      assert.deepEqual(consoleWarnings, [])
      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
