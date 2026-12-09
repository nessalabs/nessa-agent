import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const LINKED = "[data-linked]"
const TUNNEL = "[data-tunnel]"
const TUNNEL_MORE = "[data-tunnel-more]"
const TUNNEL_SWITCH = "[data-tunnel-switch]"
const TUNNEL_ADDRESS = "[data-tunnel-address]"

const TUNNEL_URL = "https://eval-quick-tunnel.trycloudflare.com"

export default story(
  {
    rule: "WEBTUNNEL-001",
    scenario: "web-tunnel-enables-displays-address-and-turns-off",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    let tunnelEnabled = false
    let tunnelStatus: "off" | "ready" = "off"

    const tunnelPayload = () => ({
      enabled: tunnelEnabled,
      mode: "quick" as const,
      hasToken: false,
      ingress: "127.0.0.1:47651",
      status: tunnelStatus,
      ...(tunnelStatus === "ready" ? { address: TUNNEL_URL } : {}),
    })

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      handle: (method, params) => {
        if (method === "pairing.pending") {
          return { ok: true, payload: { complete: true, items: [] } }
        }
        if (method === "pairing.tunnel") {
          return { ok: true, payload: tunnelPayload() }
        }
        if (method === "pairing.setTunnel") {
          tunnelEnabled = Boolean(params.enabled)
          tunnelStatus = tunnelEnabled ? "ready" : "off"
          return {
            ok: true,
            payload: {
              enabled: tunnelEnabled,
              mode: "quick",
              applies: "unchanged",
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
        "workspace to mount before opening Linked devices",
      )
      await page.keyboard.press("ControlOrMeta+,")
      await waitFor(
        () => page.locator(SETTINGS).isVisible(),
        (visible) => visible,
        abort,
        "Settings dialog to open",
      )
      await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).click()
      await page.locator(SETTINGS_TAB, { hasText: "Linked devices" }).click()

      await waitFor(
        async () => {
          const linked = page.locator(LINKED)
          if ((await linked.count()) === 0) return null
          return linked.getAttribute("data-linked")
        },
        (phase) => phase === "on",
        abort,
        "Linked devices tab to render with linking on",
      )

      const moreBtn = page.locator(TUNNEL_MORE)
      if ((await moreBtn.count()) > 0) {
        await moreBtn.click()
      }

      const tunnelGroup = page.locator(TUNNEL)
      await waitFor(
        async () =>
          (await tunnelGroup.count()) > 0
            ? tunnelGroup.getAttribute("data-tunnel-status")
            : null,
        (status) => status === "off",
        abort,
        "web tunnel group to start in off state",
      )

      await page.locator(TUNNEL_SWITCH).click()
      await waitFor(
        async () =>
          (await tunnelGroup.count()) > 0 &&
          (await tunnelGroup.getAttribute("data-tunnel-enabled")) === "true" &&
          (await tunnelGroup.getAttribute("data-tunnel-status")) === "ready",
        (ready) => ready,
        abort,
        "web tunnel group to transition to ready",
      )
      await waitFor(
        () => page.locator(TUNNEL_ADDRESS).count(),
        (count) => count === 1,
        abort,
        "ready tunnel address to render",
      )
      assert.equal((await page.locator(TUNNEL_ADDRESS).textContent())?.trim(), TUNNEL_URL)

      await page.locator(TUNNEL_SWITCH).click()
      await waitFor(
        async () =>
          (await tunnelGroup.count()) > 0 &&
          (await tunnelGroup.getAttribute("data-tunnel-enabled")) === "false" &&
          (await tunnelGroup.getAttribute("data-tunnel-status")) === "off",
        (off) => off,
        abort,
        "web tunnel group to return to off",
      )
      assert.equal(await page.locator(TUNNEL_ADDRESS).count(), 0)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
