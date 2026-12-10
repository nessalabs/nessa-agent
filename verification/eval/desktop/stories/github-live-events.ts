import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const GITHUB_ROW = '[data-setting="github"]'
const GITHUB_LIVE = "[data-github-live]"

export default story(
  {
    rule: "GHACCT-001",
    scenario: "github-live-events-toggle-help-failure-and-disconnect",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    let state: "signed_out" | "connecting" | "connected" = "signed_out"
    let liveEnabled = false
    let failLiveEnable = false
    const installUrl = "https://github.com/apps/nessa-eval/installations/new"

    const connectionPayload = () => {
      if (state === "signed_out") return { state: "signed_out", installUrl }
      if (state === "connecting") {
        return {
          state: "connecting",
          code: {
            userCode: "LIVE-9910",
            verificationUri: "https://github.com/login/device",
            expiresInSeconds: 600,
          },
          installUrl,
        }
      }
      return {
        state: "connected",
        account: { id: 919191, login: "nessa-live-user" },
        liveEvents: {
          enabled: liveEnabled,
          repositories: liveEnabled ? 1 : 0,
          gaps: 0,
        },
        installUrl,
      }
    }

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
        "github.status",
        "github.connect",
        "github.liveEvents",
        "github.disconnect",
        "vault.status",
      ],
      handle: (method, params) => {
        if (method === "github.status") {
          return { ok: true, payload: connectionPayload() }
        }
        if (method === "github.connect") {
          state = "connected"
          liveEnabled = false
          return { ok: true, payload: connectionPayload() }
        }
        if (method === "github.liveEvents") {
          const desired = Boolean((params as { enabled?: boolean } | undefined)?.enabled)
          if (desired && failLiveEnable) {
            return {
              ok: false,
              error: {
                code: "github_live_unavailable",
                message: "provider unavailable",
              },
            }
          }
          liveEnabled = desired
          return { ok: true, payload: connectionPayload() }
        }
        if (method === "github.disconnect") {
          state = "signed_out"
          liveEnabled = false
          return { ok: true, payload: connectionPayload() }
        }
        return undefined
      },
    })

    const openAccounts = async (page: typeof scripted.page) => {
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before opening Accounts",
      )
      await page.keyboard.press("ControlOrMeta+,")
      await waitFor(
        () => page.locator(SETTINGS).isVisible(),
        (visible) => visible,
        abort,
        "Settings dialog to open",
      )
      await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).first().click()
      await page.locator(SETTINGS_TAB, { hasText: "Accounts" }).first().click()
    }

    try {
      const { page } = scripted
      await page.setViewportSize({ width: 1000, height: 800 })
      await openAccounts(page)

      const row = page.locator(GITHUB_ROW)
      await waitFor(
        async () =>
          (await row.count()) > 0 ? row.getAttribute("data-github-state") : null,
        (value) => value === "signed-out",
        abort,
        "GitHub row to start signed-out",
      )
      await row.getByRole("button", { name: "Connect…", exact: true }).click()
      await waitFor(
        async () =>
          (await row.count()) > 0 ? row.getAttribute("data-github-state") : null,
        (value) => value === "connected",
        abort,
        "GitHub row to connect",
      )

      const liveRow = page.locator(GITHUB_LIVE)
      await waitFor(
        () => liveRow.count(),
        (count) => count === 1,
        abort,
        "live GitHub events row to render",
      )
      assert.equal(
        await row.locator(GITHUB_LIVE).count(),
        0,
        "live events row must not be nested inside the account row",
      )

      const toggle = liveRow.getByRole("switch", { name: "Enable live GitHub events" })
      assert.equal(await toggle.getAttribute("aria-checked"), "false")

      const help = liveRow.getByRole("button", {
        name: "About live GitHub events",
        exact: true,
      })
      const popup = page.getByRole("dialog", {
        name: "About live GitHub events",
        exact: true,
      })
      for (const width of [1000, 600]) {
        await page.setViewportSize({ width, height: 800 })
        await help.click()
        await waitFor(
          () => popup.isVisible(),
          (visible) => visible,
          abort,
          `live events help popover to open at ${width}px`,
        )
        assert.equal(await popup.locator("li").count(), 5)
        assert.ok(((await popup.textContent()) ?? "").includes("Cloudflare relay"))
        const bounds = await popup.boundingBox()
        assert.ok(
          bounds &&
            bounds.x >= 0 &&
            bounds.y >= 0 &&
            bounds.x + bounds.width <= width + 1 &&
            bounds.y + bounds.height <= 801,
          `help popover stayed in viewport at ${width}px: ${JSON.stringify(bounds)}`,
        )
        await page.keyboard.press("Escape")
        await waitFor(
          () => popup.isVisible(),
          (visible) => !visible,
          abort,
          "Escape to close live events help popover",
        )
        assert.equal(
          await help.evaluate((node) => document.activeElement === node),
          true,
          "Escape returned focus to help button",
        )
        assert.equal(
          await page.locator(SETTINGS).isVisible(),
          true,
          "Escape closed popover without closing Settings",
        )
      }

      await page.setViewportSize({ width: 1000, height: 800 })
      await toggle.click()
      await waitFor(
        async () =>
          (await toggle.count()) > 0 ? toggle.getAttribute("aria-checked") : null,
        (checked) => checked === "true",
        abort,
        "live GitHub events switch to turn on",
      )

      await page.reload()
      await openAccounts(page)
      await waitFor(
        async () =>
          (await toggle.count()) > 0 ? toggle.getAttribute("aria-checked") : null,
        (checked) => checked === "true",
        abort,
        "live GitHub events opt-in to persist across reload",
      )

      await toggle.click()
      await waitFor(
        async () =>
          (await toggle.count()) > 0 ? toggle.getAttribute("aria-checked") : null,
        (checked) => checked === "false",
        abort,
        "live GitHub events switch to turn off",
      )

      failLiveEnable = true
      await toggle.click()
      await waitFor(
        async () => ((await row.count()) > 0 ? ((await row.textContent()) ?? "") : ""),
        (text) => text.includes("Couldn't change live GitHub events"),
        abort,
        "provider failure notice to appear",
      )
      assert.equal(await toggle.getAttribute("aria-checked"), "false")

      failLiveEnable = false
      await toggle.click()
      await waitFor(
        async () =>
          (await toggle.count()) > 0 ? toggle.getAttribute("aria-checked") : null,
        (checked) => checked === "true",
        abort,
        "retry to enable live GitHub events",
      )

      await row.hover()
      await row.getByRole("button", { name: "Disconnect", exact: true }).click()
      await waitFor(
        async () =>
          (await row.count()) > 0 ? row.getAttribute("data-github-state") : null,
        (value) => value === "signed-out",
        abort,
        "disconnect to sign out GitHub row",
      )
      assert.equal(liveEnabled, false, "disconnect cleared live events opt-in")

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
